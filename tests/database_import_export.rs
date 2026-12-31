use app::models::{Database, Node, NodeJob, Role, Tenant, User, Website};
use app::support::permissions as catalog;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;
use std::fs;

async fn customer() -> laravel::Result<User> {
    let user = User::factory().create().await?;
    let role = Role::query()
        .filter(Role::name.eq(catalog::CUSTOMER_ROLE))
        .first_or_fail()
        .await?;
    user.roles().attach(role.id).await?;
    Ok(user)
}

async fn site_with_node(user: &User) -> laravel::Result<(Website, Node)> {
    let tenant = create!(Tenant {
        parent_id: None,
        name: format!("Import Export Tenant {}", user.id),
        slug: format!("import-export-tenant-{}", user.id),
        owner_id: Some(user.id),
        status: "active",
    })
    .await?;

    let node = create!(Node {
        name: format!("import-export-node-{}", user.id),
        hostname: Some("import-export.example.com".to_owned()),
        ip_address: Some("203.0.113.50".to_owned()),
        status: "online",
        last_seen_at: Some(laravel::now()),
    })
    .await?;

    let website = create!(Website {
        tenant_id: tenant.id,
        owner_id: Some(user.id),
        node_id: Some(node.id),
        name: format!("Import Export Site {}", user.id),
        slug: format!("import-export-site-{}", user.id),
        primary_domain: Some(format!("import-export-{}.example.com", user.id)),
        website_type: "laravel",
        document_root: "public",
        status: "active",
    })
    .await?;

    Ok((website, node))
}

#[laravel::test]
async fn database_export_queues_an_export_job(app: Application) -> laravel::Result<()> {
    let user = customer().await?;
    let (website, node) = site_with_node(&user).await?;

    app.post(format!("/websites/{}/databases", website.id))
        .acting_as(&user)
        .form([("name", "app"), ("engine", "postgresql")])
        .await
        .assert_redirect_to("/databases");

    let database = Database::query()
        .filter(Database::website_id.eq(website.id) & Database::name.eq("app"))
        .first_or_fail()
        .await?;

    app.post(format!("/databases/{}/export", database.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/databases");

    let job = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id) & NodeJob::kind.eq("database.export"))
        .first_or_fail()
        .await?;
    let payload: Value = serde_json::from_str(job.payload.as_deref().unwrap_or("{}"))?;
    assert_eq!(payload["database_id"].as_u64(), Some(database.id));

    let stranger = customer().await?;
    app.post(format!("/databases/{}/export", database.id))
        .acting_as(&stranger)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn database_import_queues_an_import_job(app: Application) -> laravel::Result<()> {
    let user = customer().await?;
    let (website, node) = site_with_node(&user).await?;

    app.post(format!("/websites/{}/databases", website.id))
        .acting_as(&user)
        .form([("name", "app"), ("engine", "postgresql")])
        .await
        .assert_redirect_to("/databases");

    let database = Database::query()
        .filter(Database::website_id.eq(website.id) & Database::name.eq("app"))
        .first_or_fail()
        .await?;

    app.post(format!("/databases/{}/import", database.id))
        .acting_as(&user)
        .form([("file_path", "/tmp/dump.sql")])
        .await
        .assert_redirect_to("/databases");

    let job = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id) & NodeJob::kind.eq("database.import"))
        .first_or_fail()
        .await?;
    let payload: Value = serde_json::from_str(job.payload.as_deref().unwrap_or("{}"))?;
    assert_eq!(payload["database_id"].as_u64(), Some(database.id));
    assert_eq!(payload["file_path"].as_str(), Some("/tmp/dump.sql"));

    app.post(format!("/databases/{}/import", database.id))
        .acting_as(&user)
        .from("/databases")
        .form([("file_path", "")])
        .await
        .assert_redirect_back_with_errors(&["file_path"]);

    let stranger = customer().await?;
    app.post(format!("/databases/{}/import", database.id))
        .acting_as(&stranger)
        .form([("file_path", "/tmp/dump.sql")])
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn database_import_accepts_an_uploaded_sql_file(app: Application) -> laravel::Result<()> {
    let user = customer().await?;
    let (website, node) = site_with_node(&user).await?;

    app.post(format!("/websites/{}/databases", website.id))
        .acting_as(&user)
        .form([("name", "app"), ("engine", "postgresql")])
        .await
        .assert_redirect_to("/databases");

    let database = Database::query()
        .filter(Database::website_id.eq(website.id) & Database::name.eq("app"))
        .first_or_fail()
        .await?;

    app.post(format!("/databases/{}/import", database.id))
        .acting_as(&user)
        .attach("sql_file", Attachment::from_data(&b"SELECT 1;"[..], "dump.sql"))
        .await
        .assert_redirect_to("/databases");

    let job = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id) & NodeJob::kind.eq("database.import"))
        .first_or_fail()
        .await?;
    let payload: Value = serde_json::from_str(job.payload.as_deref().unwrap_or("{}"))?;
    assert_eq!(payload["database_id"].as_u64(), Some(database.id));
    let file_path = payload["file_path"].as_str().unwrap_or_default();
    assert!(file_path.contains("database-imports"));

    let stranger = customer().await?;
    app.post(format!("/databases/{}/import", database.id))
        .acting_as(&stranger)
        .attach("sql_file", Attachment::from_data(&b"SELECT 1;"[..], "dump.sql"))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn database_backup_download_serves_existing_file(app: Application) -> laravel::Result<()> {
    use app::models::DatabaseBackup;

    let user = customer().await?;
    let website = site_with_node(&user).await?.0;
    // reuse a site with node not needed for download; create db
    app.post(format!("/websites/{}/databases", website.id))
        .acting_as(&user)
        .form([("name", "app"), ("engine", "postgresql")])
        .await
        .assert_redirect_to("/databases");

    let database = Database::query()
        .filter(Database::website_id.eq(website.id) & Database::name.eq("app"))
        .first_or_fail()
        .await?;

    let full_path = format!("{}/storage/app/backups/test-download.sql", env!("CARGO_MANIFEST_DIR"));
    if let Some(parent) = std::path::Path::new(&full_path).parent() {
        fs::create_dir_all(parent).expect("create parent");
    }
    fs::write(&full_path, b"SELECT 1;").expect("write test file");

    let backup = create!(DatabaseBackup {
        database_id: database.id,
        node_id: None,
        file_path: full_path.clone(),
        size_bytes: None,
        status: "completed",
        started_at: None,
        finished_at: None,
        restored_at: None,
    })
    .await?;

    app.get(format!("/database-backups/{}/download", backup.id))
        .acting_as(&user)
        .await
        .assert_ok();

    let stranger = customer().await?;
    app.get(format!("/database-backups/{}/download", backup.id))
        .acting_as(&stranger)
        .await
        .assert_forbidden();

    // missing file
    let missing = create!(DatabaseBackup {
        database_id: database.id,
        node_id: None,
        file_path: "backups/missing.sql",
        size_bytes: None,
        status: "completed",
        started_at: None,
        finished_at: None,
        restored_at: None,
    })
    .await?;
    app.get(format!("/database-backups/{}/download", missing.id))
        .acting_as(&user)
        .await
        .assert_status(404);

    Ok(())
}
#[laravel::test]
async fn database_backup_download_handles_storage_and_missing_paths(app: Application) -> laravel::Result<()> {
    use app::models::DatabaseBackup;

    let user = customer().await?;
    let (website, _) = site_with_node(&user).await?;

    app.post(format!("/websites/{}/databases", website.id))
        .acting_as(&user)
        .form([("name", "app"), ("engine", "postgresql")])
        .await
        .assert_redirect_to("/databases");

    let database = Database::query()
        .filter(Database::website_id.eq(website.id) & Database::name.eq("app"))
        .first_or_fail()
        .await?;

    // Relative storage path that exists.
    let relative = "backups/relative.sql";
    let full = format!("{}/storage/app/{}", env!("CARGO_MANIFEST_DIR"), relative);
    if let Some(parent) = std::path::Path::new(&full).parent() {
        fs::create_dir_all(parent).expect("create parent");
    }
    fs::write(&full, b"SELECT 2;").expect("write test file");

    let backup = create!(DatabaseBackup {
        database_id: database.id,
        node_id: None,
        file_path: relative.to_owned(),
        size_bytes: None,
        status: "completed",
        started_at: None,
        finished_at: None,
        restored_at: None,
    })
    .await?;

    app.get(format!("/database-backups/{}/download", backup.id))
        .acting_as(&user)
        .await
        .assert_ok();

    // Absolute node path that does not exist.
    let missing = create!(DatabaseBackup {
        database_id: database.id,
        node_id: None,
        file_path: "/home/veehost/tenants/1/backups/does-not-exist.sql".to_owned(),
        size_bytes: None,
        status: "completed",
        started_at: None,
        finished_at: None,
        restored_at: None,
    })
    .await?;

    app.get(format!("/database-backups/{}/download", missing.id))
        .acting_as(&user)
        .await
        .assert_status(404);

    // Tenant isolation.
    let stranger = customer().await?;
    app.get(format!("/database-backups/{}/download", backup.id))
        .acting_as(&stranger)
        .await
        .assert_forbidden();

    Ok(())
}
