use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use app::models::{Node, NodeJob, Role, Tenant, User, Website, WebsiteBackup, WebsiteLog};
use app::support::permissions as catalog;
use laravel::model::create;
use laravel::testing::prelude::*;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn unique_id() -> u64 {
    let n = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64;
    50_000_000 + (t % 1_000_000_000) + n
}

async fn customer() -> laravel::Result<User> {
    let user = User::factory().create().await?;
    let role = Role::query()
        .filter(Role::name.eq(catalog::CUSTOMER_ROLE))
        .first_or_fail()
        .await?;
    user.roles().attach(role.id).await?;
    Ok(user)
}

async fn site(user: &User, with_node: bool) -> laravel::Result<(Website, u64)> {
    let id = unique_id();
    let tenant = create!(Tenant {
        parent_id: None,
        name: format!("Backup Tenant {id}"),
        slug: format!("backup-tenant-{id}"),
        owner_id: Some(user.id),
        status: "active",
    })
    .await?;

    let node_id = if with_node {
        let node = create!(Node {
            name: format!("backup-node-{id}"),
            hostname: Some("backup.example.com".to_owned()),
            ip_address: Some("203.0.113.71".to_owned()),
            status: "online",
            last_seen_at: Some(laravel::now()),
        })
        .await?;
        Some(node.id)
    } else {
        None
    };

    let website = create!(Website {
        tenant_id: tenant.id,
        owner_id: Some(user.id),
        node_id,
        name: format!("Backup Site {id}"),
        slug: format!("backup-site-{id}"),
        primary_domain: None,
        website_type: "laravel",
        document_root: "public",
        status: "active",
    })
    .await?;

    Ok((website, tenant.id))
}

fn local_root(website: &Website, tenant_id: u64) -> PathBuf {
    PathBuf::from(format!(
        "{}/target/test-files/home/veehost/tenants/{}/sites/{}/current",
        env!("CARGO_MANIFEST_DIR"),
        tenant_id,
        website.id
    ))
}

#[laravel::test]
async fn local_backups_are_encrypted_restored_downloaded_and_deleted(app: Application) -> laravel::Result<()> {
    let user = customer().await?;
    let (website, tenant_id) = site(&user, false).await?;
    let root = local_root(&website, tenant_id);
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("public")).unwrap();
    fs::write(root.join("public/index.php"), "<?php echo 'original';").unwrap();
    fs::write(root.join(".env"), "SECRET=keep").unwrap();

    app.post(format!("/websites/{}/backups", website.id))
        .acting_as(&user)
        .form([("name", "before-release")])
        .await
        .assert_redirect_to(&format!("/websites/{}/backups", website.id));

    let backup = WebsiteBackup::query()
        .filter(WebsiteBackup::website_id.eq(website.id))
        .first_or_fail()
        .await?;
    assert_eq!(backup.name, "before-release");
    assert_eq!(backup.status, "completed");
    assert!(backup.encrypted);
    assert!(backup.size_bytes.unwrap_or(0) > 0);
    assert!(backup.checksum.is_some());
    assert!(backup.file_path.ends_with(".zip.enc"));
    assert!(app::support::backups::resolve_backup_path(&backup.file_path).exists());

    // Changing and deleting files, then restoring, returns the original content.
    fs::write(root.join("public/index.php"), "<?php echo 'changed';").unwrap();
    fs::remove_file(root.join(".env")).unwrap();
    app.post(format!("/backups/{}/restore", backup.id))
        .acting_as(&user)
        .await
        .assert_redirect_to(&format!("/websites/{}/backups", website.id));
    assert_eq!(
        fs::read_to_string(root.join("public/index.php")).unwrap(),
        "<?php echo 'original';"
    );
    assert_eq!(fs::read_to_string(root.join(".env")).unwrap(), "SECRET=keep");
    let restored = WebsiteBackup::query()
        .filter(WebsiteBackup::id.eq(backup.id))
        .first_or_fail()
        .await?;
    assert!(restored.restored_at.is_some());

    app.get(format!("/backups/{}/download", backup.id))
        .acting_as(&user)
        .await
        .assert_ok();

    let page = app
        .get(format!("/websites/{}/backups", website.id))
        .acting_as(&user)
        .await
        .assert_inertia();
    assert_eq!(page.prop("backups.0.name").and_then(|value| value.as_str()), Some("before-release"));

    let path = app::support::backups::resolve_backup_path(&backup.file_path);
    app.post(format!("/backups/{}/delete", backup.id))
        .acting_as(&user)
        .await
        .assert_redirect_to(&format!("/websites/{}/backups", website.id));
    assert_eq!(
        WebsiteBackup::query()
            .filter(WebsiteBackup::id.eq(backup.id))
            .count()
            .await?,
        0
    );
    assert!(!path.exists());

    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[laravel::test]
async fn node_backups_queue_agent_jobs_and_apply_results(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let user = customer().await?;
    let (website, _) = site(&user, true).await?;
    let node_id = website.node_id.unwrap();

    app.post(format!("/websites/{}/backups", website.id))
        .acting_as(&user)
        .form([("name", "node-backup")])
        .await
        .assert_redirect_to(&format!("/websites/{}/backups", website.id));

    let backup = WebsiteBackup::query()
        .filter(WebsiteBackup::website_id.eq(website.id))
        .first_or_fail()
        .await?;
    assert_eq!(backup.status, "pending");
    assert!(!backup.encrypted);
    assert!(backup.file_path.starts_with("/home/veehost/backups/"));

    let jobs = NodeJob::query()
        .filter(NodeJob::node_id.eq(node_id) & NodeJob::kind.eq("backup.create"))
        .get()
        .await?;
    assert_eq!(jobs.len(), 1);
    let payload = jobs[0].payload.clone().unwrap();
    let value: serde_json::Value = serde_json::from_str(&payload).unwrap();
    assert_eq!(value["backup_id"].as_u64(), Some(backup.id));
    assert_eq!(value["website_id"].as_u64(), Some(website.id));
    assert_eq!(value["root"].as_str(), Some(format!("/home/veehost/tenants/{}/sites/{}/current", website.tenant_id, website.id)).as_deref());
    assert_eq!(value["archive_path"].as_str(), Some(backup.file_path.as_str()));

    // A retry leaves the backup pending. Completion stores the reported size.
    app::support::backups::apply_job_result("backup.create", Some(&payload), false, true, None).await?;
    let pending = WebsiteBackup::query().filter(WebsiteBackup::id.eq(backup.id)).first_or_fail().await?;
    assert_eq!(pending.status, "pending");
    app::support::backups::apply_job_result(
        "backup.create",
        Some(&payload),
        true,
        false,
        Some("{\"size_bytes\":4096}"),
    )
    .await?;
    let completed = WebsiteBackup::query().filter(WebsiteBackup::id.eq(backup.id)).first_or_fail().await?;
    assert_eq!(completed.status, "completed");
    assert_eq!(completed.size_bytes, Some(4096));

    app.post(format!("/backups/{}/restore", backup.id))
        .acting_as(&user)
        .await
        .assert_redirect_to(&format!("/websites/{}/backups", website.id));
    let restore_jobs = NodeJob::query()
        .filter(NodeJob::node_id.eq(node_id) & NodeJob::kind.eq("backup.restore"))
        .get()
        .await?;
    assert_eq!(restore_jobs.len(), 1);
    let restore_payload = restore_jobs[0].payload.clone().unwrap();
    app::support::backups::apply_job_result("backup.restore", Some(&restore_payload), true, false, None).await?;
    let restored = WebsiteBackup::query().filter(WebsiteBackup::id.eq(backup.id)).first_or_fail().await?;
    assert!(restored.restored_at.is_some());

    app.post(format!("/backups/{}/delete", backup.id))
        .acting_as(&user)
        .await
        .assert_redirect_to(&format!("/websites/{}/backups", website.id));
    assert_eq!(
        NodeJob::query()
            .filter(NodeJob::node_id.eq(node_id) & NodeJob::kind.eq("backup.delete"))
            .count()
            .await?,
        1
    );

    Ok(())
}

#[laravel::test]
async fn logs_page_lists_website_logs_and_blocks_other_customers(app: Application) -> laravel::Result<()> {
    let owner = customer().await?;
    let stranger = customer().await?;
    let (website, _) = site(&owner, true).await?;

    create!(WebsiteLog {
        website_id: website.id,
        level: "info",
        source: Some("deploy".to_owned()),
        message: "Release deployed.".to_owned(),
    })
    .await?;

    let node_id = website.node_id.unwrap();
    create!(NodeJob {
        node_id,
        kind: "nginx.apply_site",
        payload: Some(serde_json::json!({"website_id": website.id}).to_string()),
        output: Some("{\"detail\":\"ok\"}".to_owned()),
        error: None,
        idempotency_key: Some(format!("logs-{}", unique_id())),
        signature: None,
        status: "completed",
        max_attempts: 3,
        available_at: None,
        completed_at: Some(laravel::now()),
        ..
    })
    .await?;

    app.get(format!("/websites/{}/logs", website.id))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Websites/Logs")
        .has_count("logs", 2);

    app.get(format!("/websites/{}/logs", website.id))
        .acting_as(&stranger)
        .await
        .assert_forbidden();
    app.get(format!("/websites/{}/backups", website.id))
        .acting_as(&stranger)
        .await
        .assert_forbidden();

    Ok(())
}
