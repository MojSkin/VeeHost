use app::models::{Database, DatabaseBackup, Node, NodeJob, Role, Tenant, User, Website};
use app::support::permissions as catalog;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

async fn customer() -> laravel::Result<User> {
    let user = User::factory().create().await?;
    let role = Role::query()
        .filter(Role::name.eq(catalog::CUSTOMER_ROLE))
        .first_or_fail()
        .await?;
    user.roles().attach(role.id).await?;
    Ok(user)
}

async fn site(user: &User) -> laravel::Result<Website> {
    let tenant = create!(Tenant {
        parent_id: None,
        name: format!("Backup Tenant {}", user.id),
        slug: format!("backup-tenant-{}", user.id),
        owner_id: Some(user.id),
        status: "active",
    })
    .await?;

    create!(Website {
        tenant_id: tenant.id,
        owner_id: Some(user.id),
        name: format!("Backup Site {}", user.id),
        slug: format!("backup-site-{}", user.id),
        primary_domain: Some(format!("backup-{}.example.com", user.id)),
        website_type: "laravel",
        document_root: "public",
        status: "active",
    })
    .await
}

#[laravel::test]
async fn database_backups_are_created_with_tenant_scoped_records(app: Application) -> laravel::Result<()> {
    let user = customer().await?;
    let website = site(&user).await?;

    app.post(format!("/websites/{}/databases", website.id))
        .acting_as(&user)
        .form([("name", "app"), ("engine", "postgresql")])
        .await
        .assert_redirect_to("/databases");

    let database = Database::query()
        .filter(Database::website_id.eq(website.id) & Database::name.eq("app"))
        .first_or_fail()
        .await?;

    app.post(format!("/databases/{}/backups", database.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/databases");

    let backup = DatabaseBackup::query()
        .filter(DatabaseBackup::database_id.eq(database.id))
        .first_or_fail()
        .await?;
    assert_eq!(backup.status, "pending");
    assert!(backup.file_path.contains(&database.tenant_id.to_string()));

    let stranger = customer().await?;
    app.post(format!("/databases/{}/backups", database.id))
        .acting_as(&stranger)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn database_backups_can_be_restored_and_deleted_by_owner(app: Application) -> laravel::Result<()> {
    let user = customer().await?;
    let website = site(&user).await?;

    app.post(format!("/websites/{}/databases", website.id))
        .acting_as(&user)
        .form([("name", "app"), ("engine", "postgresql")])
        .await
        .assert_redirect_to("/databases");

    let database = Database::query()
        .filter(Database::website_id.eq(website.id) & Database::name.eq("app"))
        .first_or_fail()
        .await?;

    app.post(format!("/databases/{}/backups", database.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/databases");

    let backup = DatabaseBackup::query()
        .filter(DatabaseBackup::database_id.eq(database.id))
        .first_or_fail()
        .await?;

    app.post(format!("/database-backups/{}/restore", backup.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/databases");

    let stranger = customer().await?;
    app.post(format!("/database-backups/{}/restore", backup.id))
        .acting_as(&stranger)
        .await
        .assert_forbidden();
    app.post(format!("/database-backups/{}/delete", backup.id))
        .acting_as(&stranger)
        .await
        .assert_forbidden();

    app.post(format!("/database-backups/{}/delete", backup.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/databases");
    assert_eq!(
        DatabaseBackup::query()
            .filter(DatabaseBackup::id.eq(backup.id))
            .count()
            .await?,
        0
    );

    Ok(())
}

#[laravel::test]
async fn database_backup_jobs_queue_expected_job_kind(app: Application) -> laravel::Result<()> {
    let user = customer().await?;
    let tenant = create!(Tenant {
        parent_id: None,
        name: format!("Backup Job Tenant {}", user.id),
        slug: format!("backup-job-tenant-{}", user.id),
        owner_id: Some(user.id),
        status: "active",
    })
    .await?;

    let node = create!(Node {
        name: format!("backup-job-node-{}", user.id),
        hostname: Some("backup-job.example.com".to_owned()),
        ip_address: Some("203.0.113.40".to_owned()),
        status: "online",
        last_seen_at: Some(laravel::now()),
    })
    .await?;

    let website = create!(Website {
        tenant_id: tenant.id,
        owner_id: Some(user.id),
        node_id: Some(node.id),
        name: format!("Backup Job Site {}", user.id),
        slug: format!("backup-job-site-{}", user.id),
        primary_domain: Some(format!("backup-job-{}.example.com", user.id)),
        website_type: "laravel",
        document_root: "public",
        status: "active",
    })
    .await?;

    app.post(format!("/websites/{}/databases", website.id))
        .acting_as(&user)
        .form([("name", "app"), ("engine", "postgresql")])
        .await
        .assert_redirect_to("/databases");

    let database = Database::query()
        .filter(Database::website_id.eq(website.id) & Database::name.eq("app"))
        .first_or_fail()
        .await?;

    app.post(format!("/databases/{}/backups", database.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/databases");

    let backup = DatabaseBackup::query()
        .filter(DatabaseBackup::database_id.eq(database.id))
        .first_or_fail()
        .await?;

    let job = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id) & NodeJob::kind.eq("database.backup"))
        .first_or_fail()
        .await?;
    let payload: Value = serde_json::from_str(job.payload.as_deref().unwrap_or("{}"))?;
    assert_eq!(payload["backup_id"].as_u64(), Some(backup.id));

    Ok(())
}
