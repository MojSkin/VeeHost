use app::models::{Database, DatabaseBackup, DatabaseConnection, DatabasePermission, DatabaseUser, Tenant, Website};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn database_manager_model_covers_users_permissions_connections_and_backups(
    app: Application,
) -> laravel::Result<()> {
    let _ = &app;

    let tenant = create!(Tenant {
        parent_id: None,
        name: "DB Tenant",
        slug: "db-tenant",
        owner_id: None,
        status: "active",
    })
    .await?;

    let site = create!(Website {
        tenant_id: tenant.id,
        name: "DB Site",
        slug: "db-site",
        website_type: "laravel",
        document_root: "public",
        status: "pending",
    })
    .await?;

    let database = create!(Database {
        tenant_id: tenant.id,
        website_id: Some(site.id),
        name: "db_site",
        engine: "postgresql",
        charset: Some("UTF8".to_owned()),
        status: "ready",
        size_bytes: Some(1024),
    })
    .await?;

    let user = create!(DatabaseUser {
        tenant_id: tenant.id,
        database_id: Some(database.id),
        username: "db_site_user",
        host: "localhost",
        password_encrypted: Some("encrypted".to_owned()),
        status: "active",
    })
    .await?;

    create!(DatabasePermission {
        database_id: database.id,
        database_user_id: user.id,
        privilege: "all",
    })
    .await?;

    create!(DatabaseConnection {
        database_id: database.id,
        node_id: None,
        host: Some("127.0.0.1".to_owned()),
        port: Some(5432),
        status: "active",
    })
    .await?;

    create!(DatabaseBackup {
        database_id: database.id,
        node_id: None,
        file_path: "/home/veehost/tenants/1/backups/db_site.sql".to_owned(),
        size_bytes: Some(2048),
        status: "completed",
        started_at: Some(laravel::now()),
        finished_at: Some(laravel::now()),
    })
    .await?;

    assert_eq!(
        Database::query()
            .filter(Database::tenant_id.eq(tenant.id))
            .count()
            .await?,
        1
    );
    assert_eq!(
        DatabaseUser::query()
            .filter(DatabaseUser::database_id.eq(database.id))
            .count()
            .await?,
        1
    );
    assert_eq!(
        DatabasePermission::query()
            .filter(DatabasePermission::database_id.eq(database.id))
            .count()
            .await?,
        1
    );
    assert_eq!(
        DatabaseConnection::query()
            .filter(DatabaseConnection::database_id.eq(database.id))
            .count()
            .await?,
        1
    );
    assert_eq!(
        DatabaseBackup::query()
            .filter(DatabaseBackup::database_id.eq(database.id))
            .count()
            .await?,
        1
    );
    assert_eq!(site.databases().count().await?, 1);

    Ok(())
}
