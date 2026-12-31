use app::models::{Database, DatabaseConnection, DatabasePermission, DatabaseUser, Role, Tenant, User, Website};
use app::support::permissions as catalog;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn customer() -> laravel::Result<User> {
    let user = User::factory().create().await?;
    let role = Role::query()
        .filter(Role::name.eq(catalog::CUSTOMER_ROLE))
        .first_or_fail()
        .await?;
    user.roles().attach(role.id).await?;
    Ok(user)
}

async fn website(user: &User, suffix: &str) -> laravel::Result<Website> {
    let tenant = create!(Tenant {
        parent_id: None,
        name: format!("Databases Page Tenant {suffix}"),
        slug: format!("databases-page-tenant-{suffix}"),
        owner_id: Some(user.id),
        status: "active",
    })
    .await?;

    create!(Website {
        tenant_id: tenant.id,
        owner_id: Some(user.id),
        name: format!("Databases Page Site {suffix}"),
        slug: format!("databases-page-site-{suffix}"),
        primary_domain: Some(format!("databases-{suffix}.example.com")),
        website_type: "laravel",
        document_root: "public",
        status: "active",
    })
    .await
}

#[laravel::test]
async fn databases_page_lists_databases_users_and_grants_for_accessible_tenants(
    app: Application,
) -> laravel::Result<()> {
    let user = customer().await?;
    let site = website(&user, "owner").await?;

    let database = create!(Database {
        tenant_id: site.tenant_id,
        website_id: Some(site.id),
        name: "app_db",
        engine: "postgresql",
        charset: Some("UTF8"),
        path: None,
        status: "active",
        size_bytes: None,
    })
    .await?;

    create!(DatabaseConnection {
        database_id: database.id,
        node_id: None,
        host: Some("127.0.0.1"),
        port: Some(5432),
        status: "active",
    })
    .await?;

    let database_user = create!(DatabaseUser {
        tenant_id: site.tenant_id,
        database_id: Some(database.id),
        username: "app_user",
        host: "localhost",
        password_encrypted: Some("secret-value"),
        status: "active",
    })
    .await?;

    let grant = create!(DatabasePermission {
        database_id: database.id,
        database_user_id: database_user.id,
        privilege: "read",
    })
    .await?;

    // Another tenant's database must not appear on the page.
    let other = customer().await?;
    let other_site = website(&other, "other").await?;
    create!(Database {
        tenant_id: other_site.tenant_id,
        website_id: Some(other_site.id),
        name: "private_db",
        engine: "mysql",
        charset: Some("utf8mb4"),
        path: None,
        status: "pending",
        size_bytes: None,
    })
    .await?;

    let page = app.get("/databases").acting_as(&user).await.assert_inertia();
    page.component("Databases/Index");
    assert_eq!(
        page.prop("databases.0.id").and_then(|value| value.as_u64()),
        Some(database.id)
    );
    assert_eq!(
        page.prop("databases.0.name").and_then(|value| value.as_str()),
        Some("app_db")
    );
    assert_eq!(
        page.prop("databases.0.engine_label").and_then(|value| value.as_str()),
        Some("PostgreSQL")
    );
    assert_eq!(
        page.prop("databases.0.website_name").and_then(|value| value.as_str()),
        Some(site.name.as_str())
    );
    assert_eq!(
        page.prop("databases.0.host").and_then(|value| value.as_str()),
        Some("127.0.0.1")
    );
    assert_eq!(
        page.prop("databases.0.port").and_then(|value| value.as_i64()),
        Some(5432)
    );
    assert_eq!(
        page.prop("databases.0.users.0.id").and_then(|value| value.as_u64()),
        Some(database_user.id)
    );
    assert_eq!(
        page.prop("databases.0.users.0.username")
            .and_then(|value| value.as_str()),
        Some("app_user")
    );
    assert!(page.prop("databases.0.users.0.password_encrypted").is_none());
    assert_eq!(
        page.prop("databases.0.grants.0.id").and_then(|value| value.as_u64()),
        Some(grant.id)
    );
    assert_eq!(
        page.prop("databases.0.grants.0.username")
            .and_then(|value| value.as_str()),
        Some("app_user")
    );
    assert_eq!(
        page.prop("databases.0.grants.0.privilege")
            .and_then(|value| value.as_str()),
        Some("read")
    );
    assert_eq!(
        page.prop("websites.0.id").and_then(|value| value.as_u64()),
        Some(site.id)
    );
    assert_eq!(page.prop("canManage").and_then(|value| value.as_bool()), Some(true));

    let databases = page.prop("databases").expect("databases prop");
    assert_eq!(databases.as_array().map(Vec::len), Some(1));
    let other_page = app.get("/databases").acting_as(&other).await.assert_inertia();
    assert_eq!(
        other_page.prop("databases.0.name").and_then(|value| value.as_str()),
        Some("private_db")
    );
    assert_eq!(
        other_page
            .prop("databases")
            .and_then(|value| value.as_array().map(Vec::len)),
        Some(1)
    );

    Ok(())
}

#[laravel::test]
async fn databases_page_user_id_matches_the_delete_user_route(app: Application) -> laravel::Result<()> {
    let user = customer().await?;
    let site = website(&user, "delete-route").await?;
    let database = create!(Database {
        tenant_id: site.tenant_id,
        website_id: Some(site.id),
        name: "delete_db",
        engine: "postgresql",
        charset: Some("UTF8"),
        path: None,
        status: "active",
        size_bytes: None,
    })
    .await?;
    let database_user = create!(DatabaseUser {
        tenant_id: site.tenant_id,
        database_id: Some(database.id),
        username: "delete_user",
        host: "localhost",
        password_encrypted: Some("secret-value"),
        status: "active",
    })
    .await?;

    let page = app.get("/databases").acting_as(&user).await.assert_inertia();
    assert_eq!(
        page.prop("databases.0.users.0.id").and_then(|value| value.as_u64()),
        Some(database_user.id)
    );
    assert_eq!(
        page.prop("databases.0.users.0.username")
            .and_then(|value| value.as_str()),
        Some("delete_user")
    );

    let stranger = customer().await?;
    app.post(format!("/database-users/{}/delete", database_user.id))
        .acting_as(&stranger)
        .await
        .assert_forbidden();
    assert_eq!(
        DatabaseUser::query()
            .filter(DatabaseUser::id.eq(database_user.id))
            .count()
            .await?,
        1
    );

    app.post(format!("/database-users/{}/delete", database_user.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/databases");
    assert_eq!(
        DatabaseUser::query()
            .filter(DatabaseUser::id.eq(database_user.id))
            .count()
            .await?,
        0
    );

    Ok(())
}

#[laravel::test]
async fn databases_forms_return_server_errors(app: Application) -> laravel::Result<()> {
    let user = customer().await?;
    let site = website(&user, "errors").await?;
    let database = create!(Database {
        tenant_id: site.tenant_id,
        website_id: Some(site.id),
        name: "error_db",
        engine: "postgresql",
        charset: Some("UTF8"),
        path: None,
        status: "active",
        size_bytes: None,
    })
    .await?;
    let database_user = create!(DatabaseUser {
        tenant_id: site.tenant_id,
        database_id: Some(database.id),
        username: "error_user",
        host: "localhost",
        password_encrypted: Some("secret-value"),
        status: "active",
    })
    .await?;

    app.post(format!("/database-users/{}/rotate-password", database_user.id))
        .acting_as(&user)
        .from("/databases")
        .form([("password", "")])
        .await
        .assert_redirect_back_with_errors(&["password"]);

    app.post(format!("/database-users/{}/rotate-password", database_user.id))
        .acting_as(&user)
        .from("/databases")
        .form([("password", &"a".repeat(256))])
        .await
        .assert_redirect_back_with_errors(&["password"]);

    app.post("/database-users/999999/delete")
        .acting_as(&user)
        .await
        .assert_not_found();

    let sqlite_database = create!(Database {
        tenant_id: site.tenant_id,
        website_id: Some(site.id),
        name: "sqlite_db",
        engine: "sqlite",
        charset: None,
        path: Some("/tmp/test.sqlite"),
        status: "active",
        size_bytes: None,
    })
    .await?;
    let sqlite_user = create!(DatabaseUser {
        tenant_id: site.tenant_id,
        database_id: Some(sqlite_database.id),
        username: "sqlite_user",
        host: "localhost",
        password_encrypted: Some("secret-value"),
        status: "active",
    })
    .await?;

    app.post(format!("/database-users/{}/rotate-password", sqlite_user.id))
        .acting_as(&user)
        .from("/databases")
        .form([("password", "secret")])
        .await
        .assert_redirect_back_with_errors(&["database"]);

    app.post(format!("/database-users/{}/delete", sqlite_user.id))
        .acting_as(&user)
        .from("/databases")
        .await
        .assert_redirect_back_with_errors(&["database"]);

    Ok(())
}

#[laravel::test]
async fn retry_password_rotation_handles_missing_and_forbidden_users(app: Application) -> laravel::Result<()> {
    let user = customer().await?;
    let site = website(&user, "retry-access").await?;
    let database = create!(Database {
        tenant_id: site.tenant_id,
        website_id: Some(site.id),
        name: "retry_db",
        engine: "postgresql",
        charset: Some("UTF8"),
        path: None,
        status: "active",
        size_bytes: None,
    })
    .await?;
    let database_user = create!(DatabaseUser {
        tenant_id: site.tenant_id,
        database_id: Some(database.id),
        username: "retry_user",
        host: "localhost",
        password_encrypted: Some("secret-value"),
        status: "failed",
    })
    .await?;

    // Missing user returns 404.
    app.post("/database-users/999999/retry-password-rotation")
        .acting_as(&user)
        .await
        .assert_not_found();

    // Another customer cannot retry someone else's user.
    let stranger = customer().await?;
    app.post(format!("/database-users/{}/retry-password-rotation", database_user.id))
        .acting_as(&stranger)
        .await
        .assert_forbidden();
    assert_eq!(
        DatabaseUser::query()
            .filter(DatabaseUser::id.eq(database_user.id))
            .first_or_fail()
            .await?
            .status,
        "failed"
    );

    // Tenant isolation: a second tenant's user is not reachable by the first user.
    let other = customer().await?;
    let other_site = website(&other, "retry-other").await?;
    let other_database = create!(Database {
        tenant_id: other_site.tenant_id,
        website_id: Some(other_site.id),
        name: "other_retry_db",
        engine: "postgresql",
        charset: Some("UTF8"),
        path: None,
        status: "active",
        size_bytes: None,
    })
    .await?;
    let other_user = create!(DatabaseUser {
        tenant_id: other_site.tenant_id,
        database_id: Some(other_database.id),
        username: "other_retry_user",
        host: "localhost",
        password_encrypted: Some("other-secret"),
        status: "failed",
    })
    .await?;

    app.post(format!("/database-users/{}/retry-password-rotation", other_user.id))
        .acting_as(&user)
        .await
        .assert_forbidden();
    assert_eq!(
        DatabaseUser::query()
            .filter(DatabaseUser::id.eq(other_user.id))
            .first_or_fail()
            .await?
            .status,
        "failed"
    );

    Ok(())
}
