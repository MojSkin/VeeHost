use app::models::{
    AuditLog, Database, DatabaseConnection, DatabasePermission, DatabaseUser, Domain, Role, Tenant, User, Website,
};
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

async fn site(user: &User) -> laravel::Result<(Website, Domain)> {
    let tenant = create!(Tenant {
        name: "Database Tenant",
        slug: format!("database-tenant-{}", user.id),
        owner_id: Some(user.id),
        status: "active",
    })
    .await?;

    let website = create!(Website {
        tenant_id: tenant.id,
        owner_id: Some(user.id),
        name: "Database Site",
        slug: format!("database-site-{}", user.id),
        primary_domain: Some(format!("database-{}.example.com", user.id)),
        website_type: "laravel",
        document_root: "public",
        status: "pending",
    })
    .await?;

    let domain = create!(Domain {
        website_id: website.id,
        tenant_id: tenant.id,
        name: format!("database-{}.example.com", user.id),
        kind: "primary",
        status: "active",
        ssl_enabled: false,
    })
    .await?;

    Ok((website, domain))
}

#[laravel::test]
async fn databases_are_created_for_postgresql_mysql_and_sqlite_with_defaults(app: Application) -> laravel::Result<()> {
    let user = customer().await?;
    let (website, _) = site(&user).await?;

    app.post(format!("/websites/{}/databases", website.id))
        .acting_as(&user)
        .form([("name", "App_DB"), ("engine", "Postgres")])
        .await
        .assert_redirect_to("/databases");

    let postgres = Database::query()
        .filter(Database::name.eq("app_db"))
        .first_or_fail()
        .await?;
    assert_eq!(postgres.tenant_id, website.tenant_id);
    assert_eq!(postgres.website_id, Some(website.id));
    assert_eq!(postgres.engine, "postgresql");
    assert_eq!(postgres.charset.as_deref(), Some("UTF8"));
    assert_eq!(postgres.path, None);
    assert_eq!(postgres.status, "pending");

    let connection = DatabaseConnection::query()
        .filter(DatabaseConnection::database_id.eq(postgres.id))
        .first_or_fail()
        .await?;
    assert_eq!(connection.host.as_deref(), Some("127.0.0.1"));
    assert_eq!(connection.port, Some(5432));
    assert_eq!(connection.status, "active");

    app.post(format!("/websites/{}/databases", website.id))
        .acting_as(&user)
        .form([("name", "shop"), ("engine", "mysql")])
        .await
        .assert_redirect_to("/databases");

    let mysql = Database::query()
        .filter(Database::name.eq("shop"))
        .first_or_fail()
        .await?;
    assert_eq!(mysql.engine, "mysql");
    assert_eq!(mysql.charset.as_deref(), Some("utf8mb4"));
    let connection = DatabaseConnection::query()
        .filter(DatabaseConnection::database_id.eq(mysql.id))
        .first_or_fail()
        .await?;
    assert_eq!(connection.port, Some(3306));

    app.post(format!("/websites/{}/databases", website.id))
        .acting_as(&user)
        .form([("name", "local"), ("engine", "sqlite")])
        .await
        .assert_redirect_to("/databases");

    let sqlite = Database::query()
        .filter(Database::name.eq("local"))
        .first_or_fail()
        .await?;
    assert_eq!(sqlite.engine, "sqlite");
    assert_eq!(sqlite.charset, None);
    let path = sqlite.path.expect("sqlite path");
    assert_eq!(
        path,
        format!(
            "/home/veehost/tenants/{}/sites/{}/shared/database/local.sqlite",
            website.tenant_id, website.id
        )
    );
    assert!(!path.contains("/current"));
    let connection = DatabaseConnection::query()
        .filter(DatabaseConnection::database_id.eq(sqlite.id))
        .first_or_fail()
        .await?;
    assert_eq!(connection.host, None);
    assert_eq!(connection.port, None);

    Ok(())
}

#[laravel::test]
async fn database_validation_rejects_bad_names_engines_charsets_and_duplicates(
    app: Application,
) -> laravel::Result<()> {
    let user = customer().await?;
    let (website, _) = site(&user).await?;
    let url = format!("/websites/{}/databases", website.id);

    app.post(&url)
        .acting_as(&user)
        .from("/websites")
        .form([("name", "../etc"), ("engine", "postgresql")])
        .await
        .assert_redirect_back_with_errors(&["name"]);

    app.post(&url)
        .acting_as(&user)
        .from("/websites")
        .form([("name", "postgres"), ("engine", "postgresql")])
        .await
        .assert_redirect_back_with_errors(&["name"]);

    app.post(&url)
        .acting_as(&user)
        .from("/websites")
        .form([("name", "app"), ("engine", "oracle")])
        .await
        .assert_redirect_back_with_errors(&["engine"]);

    app.post(&url)
        .acting_as(&user)
        .from("/websites")
        .form([("name", "local"), ("engine", "sqlite"), ("charset", "UTF8")])
        .await
        .assert_redirect_back_with_errors(&["charset"]);

    app.post(&url)
        .acting_as(&user)
        .from("/websites")
        .form([("name", "app"), ("engine", "oracle")])
        .await
        .assert_redirect_back_with_errors(&["engine"]);

    app.post(&url)
        .acting_as(&user)
        .form([("name", "app"), ("engine", "postgresql")])
        .await
        .assert_redirect_to("/databases");

    app.post(&url)
        .acting_as(&user)
        .from("/websites")
        .form([("name", "app"), ("engine", "postgresql")])
        .await
        .assert_redirect_back_with_errors(&["name"]);

    assert_eq!(Database::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn database_users_are_encrypted_and_grants_can_be_added_and_revoked(app: Application) -> laravel::Result<()> {
    let user = customer().await?;
    let (website, _) = site(&user).await?;

    app.post(format!("/websites/{}/databases", website.id))
        .acting_as(&user)
        .form([("name", "app"), ("engine", "postgresql")])
        .await
        .assert_redirect_to("/databases");

    let database = Database::query()
        .filter(Database::name.eq("app"))
        .first_or_fail()
        .await?;

    app.post(format!("/databases/{}/users", database.id))
        .acting_as(&user)
        .form([("username", "App_User"), ("password", "s3cret!pass")])
        .await
        .assert_redirect_to("/databases");

    let database_user = DatabaseUser::query()
        .filter(DatabaseUser::database_id.eq(database.id))
        .first_or_fail()
        .await?;
    let database_user_id = database_user.id.to_string();
    assert_eq!(database_user.tenant_id, website.tenant_id);
    assert_eq!(database_user.username, "app_user");
    assert_eq!(database_user.host, "localhost");
    assert_eq!(database_user.status, "active");

    let encrypted = database_user.password_encrypted.clone().expect("encrypted password");
    assert_ne!(encrypted, "s3cret!pass");
    assert_eq!(laravel::crypt::decrypt_string(&encrypted)?, "s3cret!pass");

    let audit = AuditLog::query()
        .filter(AuditLog::action.eq("databases.user_created"))
        .get()
        .await?;
    assert!(
        audit
            .iter()
            .all(|entry| { !entry.description.as_deref().unwrap_or_default().contains("s3cret!pass") })
    );

    app.post(format!("/databases/{}/users", database.id))
        .acting_as(&user)
        .from("/websites")
        .form([("username", "bad name")])
        .await
        .assert_redirect_back_with_errors(&["username"]);

    app.post(format!("/databases/{}/users", database.id))
        .acting_as(&user)
        .from("/websites")
        .form([("username", "app_user")])
        .await
        .assert_redirect_back_with_errors(&["username"]);

    app.post(format!("/databases/{}/grants", database.id))
        .acting_as(&user)
        .form([("database_user_id", database_user_id.as_str()), ("privilege", "READ")])
        .await
        .assert_redirect_to("/databases");

    let permission = DatabasePermission::query()
        .filter(
            DatabasePermission::database_id.eq(database.id) & DatabasePermission::database_user_id.eq(database_user.id),
        )
        .first_or_fail()
        .await?;
    assert_eq!(permission.privilege, "read");

    app.post(format!("/databases/{}/grants", database.id))
        .acting_as(&user)
        .from("/websites")
        .form([("database_user_id", database_user_id.as_str()), ("privilege", "read")])
        .await
        .assert_redirect_back_with_errors(&["privilege"]);

    app.post(format!("/databases/{}/grants", database.id))
        .acting_as(&user)
        .from("/websites")
        .form([
            ("database_user_id", database_user_id.as_str()),
            ("privilege", "superuser"),
        ])
        .await
        .assert_redirect_back_with_errors(&["privilege"]);

    // A user from another tenant cannot be granted access.
    let other = customer().await?;
    let (other_website, _) = site(&other).await?;
    app.post(format!("/websites/{}/databases", other_website.id))
        .acting_as(&other)
        .form([("name", "app"), ("engine", "postgresql")])
        .await
        .assert_redirect_to("/databases");
    let other_database = Database::query()
        .filter(Database::tenant_id.eq(other_website.tenant_id) & Database::name.eq("app"))
        .first_or_fail()
        .await?;
    app.post(format!("/databases/{}/users", other_database.id))
        .acting_as(&other)
        .form([("username", "other_user")])
        .await
        .assert_redirect_to("/databases");
    let other_user = DatabaseUser::query()
        .filter(DatabaseUser::database_id.eq(other_database.id))
        .first_or_fail()
        .await?;
    let other_user_id = other_user.id.to_string();
    app.post(format!("/databases/{}/grants", database.id))
        .acting_as(&user)
        .from("/websites")
        .form([("database_user_id", other_user_id.as_str()), ("privilege", "read")])
        .await
        .assert_redirect_back_with_errors(&["database_user_id"]);

    app.post(format!("/database-permissions/{}/delete", permission.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/databases");
    assert_eq!(
        DatabasePermission::query()
            .filter(DatabasePermission::database_id.eq(database.id))
            .count()
            .await?,
        0
    );

    app.post(format!("/databases/{}/delete", database.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/databases");
    assert_eq!(
        DatabaseUser::query()
            .filter(DatabaseUser::database_id.eq(database.id))
            .count()
            .await?,
        0
    );
    assert_eq!(
        DatabaseConnection::query()
            .filter(DatabaseConnection::database_id.eq(database.id))
            .count()
            .await?,
        0
    );

    Ok(())
}

#[laravel::test]
async fn sqlite_databases_reject_server_users_and_grants(app: Application) -> laravel::Result<()> {
    let user = customer().await?;
    let (website, _) = site(&user).await?;

    app.post(format!("/websites/{}/databases", website.id))
        .acting_as(&user)
        .form([("name", "local"), ("engine", "sqlite")])
        .await
        .assert_redirect_to("/databases");

    let database = Database::query()
        .filter(Database::name.eq("local"))
        .first_or_fail()
        .await?;

    app.post(format!("/databases/{}/users", database.id))
        .acting_as(&user)
        .from("/websites")
        .form([("username", "app_user")])
        .await
        .assert_redirect_back_with_errors(&["database"]);

    app.post(format!("/databases/{}/grants", database.id))
        .acting_as(&user)
        .from("/websites")
        .form([("database_user_id", "0"), ("privilege", "read")])
        .await
        .assert_redirect_back_with_errors(&["database"]);

    assert_eq!(DatabaseUser::query().count().await?, 0);
    assert_eq!(DatabasePermission::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn other_customers_cannot_manage_databases(app: Application) -> laravel::Result<()> {
    let owner = customer().await?;
    let stranger = customer().await?;
    let (website, _) = site(&owner).await?;

    app.post(format!("/websites/{}/databases", website.id))
        .acting_as(&owner)
        .form([("name", "private"), ("engine", "postgresql")])
        .await
        .assert_redirect_to("/databases");

    let database = Database::query()
        .filter(Database::name.eq("private"))
        .first_or_fail()
        .await?;
    app.post(format!("/databases/{}/users", database.id))
        .acting_as(&owner)
        .form([("username", "private_user")])
        .await
        .assert_redirect_to("/databases");
    let database_user = DatabaseUser::query()
        .filter(DatabaseUser::database_id.eq(database.id))
        .first_or_fail()
        .await?;
    let database_user_id = database_user.id.to_string();
    app.post(format!("/databases/{}/grants", database.id))
        .acting_as(&owner)
        .form([("database_user_id", database_user_id.as_str()), ("privilege", "all")])
        .await
        .assert_redirect_to("/databases");
    let permission = DatabasePermission::query()
        .filter(DatabasePermission::database_id.eq(database.id))
        .first_or_fail()
        .await?;

    app.post(format!("/websites/{}/databases", website.id))
        .acting_as(&stranger)
        .form([("name", "hijack"), ("engine", "postgresql")])
        .await
        .assert_forbidden();

    app.post(format!("/databases/{}/delete", database.id))
        .acting_as(&stranger)
        .await
        .assert_forbidden();

    app.post(format!("/databases/{}/users", database.id))
        .acting_as(&stranger)
        .form([("username", "hijack_user")])
        .await
        .assert_forbidden();

    app.post(format!("/databases/{}/grants", database.id))
        .acting_as(&stranger)
        .form([("database_user_id", database_user_id.as_str()), ("privilege", "all")])
        .await
        .assert_forbidden();

    app.post(format!("/database-permissions/{}/delete", permission.id))
        .acting_as(&stranger)
        .await
        .assert_forbidden();

    assert!(
        Database::query()
            .filter(Database::id.eq(database.id))
            .first()
            .await?
            .is_some()
    );
    assert!(
        DatabaseUser::query()
            .filter(DatabaseUser::id.eq(database_user.id))
            .first()
            .await?
            .is_some()
    );
    assert!(
        DatabasePermission::query()
            .filter(DatabasePermission::id.eq(permission.id))
            .first()
            .await?
            .is_some()
    );

    Ok(())
}
