use std::collections::HashMap;

use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::json;

use crate::models::{Database, DatabaseConnection, DatabasePermission, DatabaseUser, User, Website, WebsitePolicy};
use crate::support::{access, audit, databases as engines, hosting, permissions};

#[laravel::input]
#[validate(authenticated)]
pub struct SaveDatabase {
    #[validate(required, max_length(120))]
    name: String,
    #[validate(required, max_length(20))]
    engine: String,
    #[validate(max_length(40))]
    charset: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct SaveDatabaseUser {
    #[validate(required, max_length(120))]
    username: String,
    password: Option<String>,
    #[validate(max_length(120))]
    host: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct RotateDatabaseUserPassword {
    #[serde(alias = "new_password")]
    password: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct SaveGrant {
    database_user_id: u64,
    #[validate(required, max_length(40))]
    privilege: String,
}

#[derive(Serialize)]
pub struct DatabaseUserRow {
    pub id: u64,
    pub username: String,
    pub host: String,
    pub status: String,
}

#[derive(Serialize)]
pub struct GrantRow {
    pub id: u64,
    pub database_user_id: u64,
    pub username: String,
    pub privilege: String,
}

#[derive(Serialize)]
pub struct DatabaseRow {
    pub id: u64,
    pub name: String,
    pub engine: String,
    pub engine_label: String,
    pub charset: Option<String>,
    pub path: Option<String>,
    pub status: String,
    pub size_bytes: Option<i64>,
    pub website_id: Option<u64>,
    pub website_name: Option<String>,
    pub host: Option<String>,
    pub port: Option<i32>,
    pub supports_users: bool,
    pub users: Vec<DatabaseUserRow>,
    pub grants: Vec<GrantRow>,
}

/// List databases, their users and grants for the websites the user can access.
pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    access::authorize(&user, permissions::DATABASES_MANAGE).await?;

    let all_websites = Website::query().order_by(Website::name.asc()).get().await?;
    let mut websites = Vec::new();
    let mut website_names: HashMap<u64, String> = HashMap::new();
    for website in all_websites {
        if !access::can_access_tenant(&user, website.tenant_id).await? {
            continue;
        }
        website_names.insert(website.id, website.name.clone());
        websites.push(website);
    }

    let databases = Database::query().order_by(Database::id.desc()).get().await?;
    let mut rows = Vec::new();
    for database in databases {
        if !access::can_access_tenant(&user, database.tenant_id).await? {
            continue;
        }

        let connection = DatabaseConnection::query()
            .filter(DatabaseConnection::database_id.eq(database.id))
            .order_by(DatabaseConnection::id.desc())
            .first()
            .await?;

        let users = DatabaseUser::query()
            .filter(DatabaseUser::database_id.eq(database.id) & DatabaseUser::tenant_id.eq(database.tenant_id))
            .order_by(DatabaseUser::id.asc())
            .get()
            .await?;
        let user_rows: Vec<DatabaseUserRow> = users
            .iter()
            .map(|user| DatabaseUserRow {
                id: user.id,
                username: user.username.clone(),
                host: user.host.clone(),
                status: user.status.clone(),
            })
            .collect();

        let permissions = DatabasePermission::query()
            .filter(DatabasePermission::database_id.eq(database.id))
            .order_by(DatabasePermission::id.asc())
            .get()
            .await?;
        let mut grants = Vec::with_capacity(permissions.len());
        for permission in permissions {
            let username = DatabaseUser::query()
                .filter(
                    DatabaseUser::id.eq(permission.database_user_id) & DatabaseUser::tenant_id.eq(database.tenant_id),
                )
                .first()
                .await?
                .map(|user| user.username)
                .unwrap_or_else(|| "unknown".to_owned());

            grants.push(GrantRow {
                id: permission.id,
                database_user_id: permission.database_user_id,
                username,
                privilege: permission.privilege,
            });
        }

        rows.push(DatabaseRow {
            id: database.id,
            name: database.name.clone(),
            engine: database.engine.clone(),
            engine_label: engines::engine_label(&database.engine).to_owned(),
            charset: database.charset.clone(),
            path: database.path.clone(),
            status: database.status.clone(),
            size_bytes: database.size_bytes,
            website_id: database.website_id,
            website_name: database.website_id.and_then(|id| website_names.get(&id).cloned()),
            host: connection.as_ref().and_then(|row| row.host.clone()),
            port: connection.as_ref().and_then(|row| row.port),
            supports_users: engines::supports_server_users(&database.engine),
            users: user_rows,
            grants,
        });
    }

    let website_options: Vec<serde_json::Value> = websites
        .iter()
        .map(|website| json!({ "id": website.id, "name": website.name, "slug": website.slug }))
        .collect();

    Ok(inertia::render(
        "Databases/Index",
        props! {
            databases => rows,
            websites => website_options,
            engines => engines::ENGINES,
            privileges => engines::PRIVILEGES,
            canManage => access::has_permission(&user, permissions::DATABASES_MANAGE).await?,
        },
    ))
}

async fn managed_database(user: &User, database_id: u64) -> laravel::Result<Database> {
    access::authorize(user, permissions::DATABASES_MANAGE).await?;

    let Some(database) = Database::query().filter(Database::id.eq(database_id)).first().await? else {
        return Err(laravel::abort(404));
    };

    if !access::can_access_tenant(user, database.tenant_id).await? {
        return Err(laravel::abort(403));
    }

    Ok(database)
}

async fn database_website(database: &Database) -> laravel::Result<Option<Website>> {
    let Some(website_id) = database.website_id else {
        return Ok(None);
    };

    Website::query().filter(Website::id.eq(website_id)).first().await
}

async fn queue_database_job(website: &Website, kind: &str, payload: serde_json::Value) -> laravel::Result<()> {
    if website.node_id.is_some() {
        hosting::queue_job(website, kind, payload).await?;
    }

    Ok(())
}

pub async fn store(
    user: Authenticated<User>,
    Params(website_id): Params<u64>,
    Valid(form): Valid<SaveDatabase>,
) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::DATABASES_MANAGE).await?;

    let Some(website) = Website::query().filter(Website::id.eq(website_id)).first().await? else {
        return Err(laravel::abort(404));
    };

    if !WebsitePolicy::manage(&user, &website).await? {
        return Err(laravel::abort(403));
    }

    let Some(engine) = engines::normalize_engine(&form.engine) else {
        invalid!(engine => "The engine must be postgresql, mysql, mariadb or sqlite.");
    };

    let name = form.name.trim().to_ascii_lowercase();
    if !engines::valid_identifier(&name) {
        invalid!(name => "The database name must start with a letter or underscore and use lowercase letters, digits and underscores.");
    }
    if engines::reserved_name(&name) {
        invalid!(name => "This database name is reserved.");
    }

    let exists = Database::query()
        .filter(Database::tenant_id.eq(website.tenant_id) & Database::name.eq(&name))
        .first()
        .await?
        .is_some();
    if exists {
        invalid!(name => "This database name is already in use.");
    }

    let charset = match form.charset.as_deref().map(str::trim).filter(|value| !value.is_empty()) {
        Some(value) => {
            if engine == "sqlite" {
                invalid!(charset => "SQLite databases do not use a charset.");
            }
            if !engines::valid_charset(value) {
                invalid!(charset => "The charset is not valid.");
            }
            Some(value.to_owned())
        }
        None => engines::default_charset(engine).map(str::to_owned),
    };

    let path = (engine == "sqlite").then(|| engines::sqlite_path(website.tenant_id, Some(website.id), &name));

    let database = create!(Database {
        tenant_id: website.tenant_id,
        website_id: Some(website.id),
        name: &name,
        engine,
        charset: charset.as_deref(),
        path: path.as_deref(),
        status: "pending",
        size_bytes: None,
    })
    .await?;

    let (host, port) = engines::connection_defaults(engine);
    create!(DatabaseConnection {
        database_id: database.id,
        node_id: website.node_id,
        host,
        port,
        status: "active",
    })
    .await?;

    if engine == "sqlite" {
        queue_database_job(
            &website,
            "database_sqlite.create",
            json!({
                "database_id": database.id,
                "website_id": website.id,
                "engine": engine,
                "name": name.as_str(),
                "path": path.as_deref(),
            }),
        )
        .await?;
    } else {
        queue_database_job(
            &website,
            "database.create",
            json!({
                "database_id": database.id,
                "website_id": website.id,
                "engine": engine,
                "name": name.as_str(),
                "charset": charset.as_deref(),
            }),
        )
        .await?;
    }

    audit::record(
        Some(&user),
        "databases.created",
        &format!(
            "Created {} database '{}' on website '{}'",
            engines::engine_label(engine),
            name,
            website.name
        ),
    )
    .await?;

    Ok(Redirect::to("/databases").with(
        "status",
        format!("{} database {} was created.", engines::engine_label(engine), name),
    ))
}

pub async fn destroy(user: Authenticated<User>, Params(database_id): Params<u64>) -> laravel::Result<Redirect> {
    let database = managed_database(&user, database_id).await?;
    let name = database.name.clone();
    let engine = database.engine.clone();

    if engine != "sqlite"
        && let Some(website) = database_website(&database).await?
    {
        queue_database_job(
            &website,
            "database.delete",
            json!({
                "database_id": database.id,
                "website_id": website.id,
                "engine": engine.as_str(),
                "name": name.as_str(),
            }),
        )
        .await?;
    }

    database.delete().await?;

    audit::record(
        Some(&user),
        "databases.deleted",
        &format!("Deleted {} database '{}'", engines::engine_label(&engine), name),
    )
    .await?;

    Ok(Redirect::to("/databases").with(
        "status",
        format!("{} database {} was deleted.", engines::engine_label(&engine), name),
    ))
}

pub async fn store_user(
    user: Authenticated<User>,
    Params(database_id): Params<u64>,
    Valid(form): Valid<SaveDatabaseUser>,
) -> laravel::Result<Redirect> {
    let database = managed_database(&user, database_id).await?;

    if !engines::supports_server_users(&database.engine) {
        invalid!(database => "SQLite databases do not support server users.");
    }

    let username = form.username.trim().to_ascii_lowercase();
    if !engines::valid_identifier(&username) {
        invalid!(username => "The username must start with a letter or underscore and use lowercase letters, digits and underscores.");
    }
    if engines::reserved_name(&username) {
        invalid!(username => "This username is reserved.");
    }

    let exists = DatabaseUser::query()
        .filter(DatabaseUser::tenant_id.eq(database.tenant_id) & DatabaseUser::username.eq(&username))
        .first()
        .await?
        .is_some();
    if exists {
        invalid!(username => "This username is already in use.");
    }

    let host = form
        .host
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("localhost");
    if !engines::valid_user_host(host) {
        invalid!(host => "The host is not valid.");
    }

    let password = form
        .password
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if let Some(password) = password
        && (password.len() > 255 || password.chars().any(char::is_control))
    {
        invalid!(password => "The password is not valid.");
    }

    let password_encrypted = match password {
        Some(password) => Some(laravel::crypt::encrypt_string(password)?),
        None => None,
    };

    let website = database_website(&database).await?;
    let queued = website.as_ref().is_some_and(|site| site.node_id.is_some());
    let database_user = create!(DatabaseUser {
        tenant_id: database.tenant_id,
        database_id: Some(database.id),
        username: &username,
        host,
        password_encrypted: password_encrypted.as_deref(),
        status: if queued { "pending" } else { "active" },
    })
    .await?;

    if let Some(website) = website.as_ref() {
        let mut payload = json!({
            "database_user_id": database_user.id,
            "database_id": database.id,
            "website_id": website.id,
            "engine": database.engine.as_str(),
            "database": database.name.as_str(),
            "username": username.as_str(),
            "host": host,
        });
        if let Some(password) = password {
            payload["password"] = json!(password);
        }

        queue_database_job(website, "database_user.create", payload).await?;
    }

    audit::record(
        Some(&user),
        "databases.user_created",
        &format!("Created database user '{}' for database '{}'", username, database.name),
    )
    .await?;

    Ok(Redirect::to("/databases").with("status", format!("Database user {} was created.", username)))
}

/// Replace a database user's stored password. The new secret is encrypted and never logged or flashed.
pub async fn rotate_password(
    user: Authenticated<User>,
    Params(database_user_id): Params<u64>,
    Valid(form): Valid<RotateDatabaseUserPassword>,
) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::DATABASES_MANAGE).await?;

    let Some(mut database_user) = DatabaseUser::query()
        .filter(DatabaseUser::id.eq(database_user_id))
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    if !access::can_access_tenant(&user, database_user.tenant_id).await? {
        return Err(laravel::abort(403));
    }

    let Some(database_id) = database_user.database_id else {
        invalid!(database => "The database user is not linked to a database.");
    };

    let Some(database) = Database::query()
        .filter(Database::id.eq(database_id) & Database::tenant_id.eq(database_user.tenant_id))
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    if !engines::supports_server_users(&database.engine) {
        invalid!(database => "SQLite databases do not support server users.");
    }

    let password = form.password.as_deref().unwrap_or_default().trim();
    if password.is_empty() {
        invalid!(password => "The new password is required.");
    }
    if password.len() > 255 || password.chars().any(char::is_control) {
        invalid!(password => "The password is not valid.");
    }

    let website = database_website(&database).await?;
    let queued = website.as_ref().is_some_and(|site| site.node_id.is_some());
    let password_encrypted = laravel::crypt::encrypt_string(password)?;
    update!(database_user {
        password_encrypted: Some(password_encrypted.as_str()),
        status: if queued { "pending" } else { "active" },
    })
    .await?;

    if let Some(website) = website.as_ref() {
        let mut payload = json!({
            "database_user_id": database_user.id,
            "database_id": database.id,
            "website_id": website.id,
            "engine": database.engine.as_str(),
            "database": database.name.as_str(),
            "username": database_user.username.as_str(),
            "host": database_user.host.as_str(),
        });
        payload["password"] = json!(password);
        queue_database_job(website, "database_user.rotate_password", payload).await?;
    }

    audit::record(
        Some(&user),
        "databases.user_password_rotated",
        &format!(
            "Rotated password for database user '{}' on database '{}'",
            database_user.username, database.name
        ),
    )
    .await?;

    let message = if queued {
        format!(
            "Password rotation for database user {} was queued.",
            database_user.username
        )
    } else {
        format!("Password for database user {} was rotated.", database_user.username)
    };

    Ok(Redirect::to("/databases").with("status", message))
}

/// Retry a failed password rotation using the already stored replacement password.
pub async fn retry_password_rotation(
    user: Authenticated<User>,
    Params(database_user_id): Params<u64>,
) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::DATABASES_MANAGE).await?;

    let Some(mut database_user) = DatabaseUser::query()
        .filter(DatabaseUser::id.eq(database_user_id))
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    if !access::can_access_tenant(&user, database_user.tenant_id).await? {
        return Err(laravel::abort(403));
    }

    if database_user.status != "failed" {
        invalid!(status => "Password rotation is not in a failed state.");
    }

    let Some(password_encrypted) = database_user.password_encrypted.clone() else {
        invalid!(password => "The stored replacement password is missing.");
    };
    let password = laravel::crypt::decrypt_string(&password_encrypted)?;
    if password.is_empty() || password.len() > 255 || password.chars().any(char::is_control) {
        invalid!(password => "The stored replacement password is not valid.");
    }

    let Some(database_id) = database_user.database_id else {
        invalid!(database => "The database user is not linked to a database.");
    };
    let Some(database) = Database::query()
        .filter(Database::id.eq(database_id) & Database::tenant_id.eq(database_user.tenant_id))
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    if !engines::supports_server_users(&database.engine) {
        invalid!(database => "SQLite databases do not support server users.");
    }

    let website = database_website(&database).await?;
    let Some(website) = website else {
        update!(database_user { status: "active" }).await?;
        return Ok(Redirect::to("/databases").with(
            "status",
            format!("Password for database user {} was rotated.", database_user.username),
        ));
    };

    if website.node_id.is_none() {
        update!(database_user { status: "active" }).await?;
        return Ok(Redirect::to("/databases").with(
            "status",
            format!("Password for database user {} was rotated.", database_user.username),
        ));
    }

    let mut payload = json!({
        "database_user_id": database_user.id,
        "database_id": database.id,
        "website_id": website.id,
        "engine": database.engine.as_str(),
        "database": database.name.as_str(),
        "username": database_user.username.as_str(),
        "host": database_user.host.as_str(),
    });
    payload["password"] = json!(password);
    queue_database_job(&website, "database_user.rotate_password", payload).await?;

    update!(database_user { status: "pending" }).await?;

    audit::record(
        Some(&user),
        "databases.user_password_rotation_retried",
        &format!(
            "Retried password rotation for database user '{}' on database '{}'",
            database_user.username, database.name
        ),
    )
    .await?;

    Ok(Redirect::to("/databases").with(
        "status",
        format!(
            "Password rotation for database user {} was queued.",
            database_user.username
        ),
    ))
}

/// Delete a database user locally and queue removal of the server role or MySQL user.
pub async fn destroy_user(
    user: Authenticated<User>,
    Params(database_user_id): Params<u64>,
) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::DATABASES_MANAGE).await?;

    let Some(database_user) = DatabaseUser::query()
        .filter(DatabaseUser::id.eq(database_user_id))
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    if !access::can_access_tenant(&user, database_user.tenant_id).await? {
        return Err(laravel::abort(403));
    }

    let Some(database_id) = database_user.database_id else {
        invalid!(database => "The database user is not linked to a database.");
    };
    let Some(database) = Database::query()
        .filter(Database::id.eq(database_id) & Database::tenant_id.eq(database_user.tenant_id))
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    if !engines::supports_server_users(&database.engine) {
        invalid!(database => "SQLite databases do not support server users.");
    }

    let username = database_user.username.clone();
    if let Some(website) = database_website(&database).await? {
        queue_database_job(
            &website,
            "database_user.delete",
            json!({
                "database_user_id": database_user.id,
                "database_id": database.id,
                "website_id": website.id,
                "engine": database.engine.as_str(),
                "database": database.name.as_str(),
                "username": username.as_str(),
                "host": database_user.host.as_str(),
            }),
        )
        .await?;
    }

    database_user.delete().await?;

    audit::record(
        Some(&user),
        "databases.user_deleted",
        &format!("Deleted database user '{}' from database '{}'", username, database.name),
    )
    .await?;

    Ok(Redirect::to("/databases").with("status", format!("Database user {} was deleted.", username)))
}

pub async fn grant(
    user: Authenticated<User>,
    Params(database_id): Params<u64>,
    Valid(form): Valid<SaveGrant>,
) -> laravel::Result<Redirect> {
    let database = managed_database(&user, database_id).await?;

    if !engines::supports_server_users(&database.engine) {
        invalid!(database => "SQLite databases use file permissions, not grants.");
    }

    let Some(database_user) = DatabaseUser::query()
        .filter(DatabaseUser::id.eq(form.database_user_id))
        .first()
        .await?
    else {
        invalid!(database_user_id => "The selected database user does not exist.");
    };

    if database_user.tenant_id != database.tenant_id {
        invalid!(database_user_id => "The selected database user does not belong to this database.");
    }

    let privilege = form.privilege.trim().to_ascii_lowercase();
    if !engines::valid_privilege(&privilege) {
        invalid!(privilege => "The privilege must be all, read or write.");
    }

    let exists = DatabasePermission::query()
        .filter(
            DatabasePermission::database_id.eq(database.id)
                & DatabasePermission::database_user_id.eq(database_user.id)
                & DatabasePermission::privilege.eq(&privilege),
        )
        .first()
        .await?
        .is_some();
    if exists {
        invalid!(privilege => "This grant already exists.");
    }

    let permission = create!(DatabasePermission {
        database_id: database.id,
        database_user_id: database_user.id,
        privilege: &privilege,
    })
    .await?;

    if let Some(website) = database_website(&database).await? {
        queue_database_job(
            &website,
            "database_grant.add",
            json!({
                "permission_id": permission.id,
                "database_id": database.id,
                "database_user_id": database_user.id,
                "website_id": website.id,
                "engine": database.engine.as_str(),
                "database": database.name.as_str(),
                "username": database_user.username.as_str(),
                "host": database_user.host.as_str(),
                "privilege": privilege.as_str(),
            }),
        )
        .await?;
    }

    audit::record(
        Some(&user),
        "databases.granted",
        &format!(
            "Granted '{}' on database '{}' to user '{}'",
            privilege, database.name, database_user.username
        ),
    )
    .await?;

    Ok(Redirect::to("/databases").with(
        "status",
        format!("Grant {} was added for {}.", privilege, database_user.username),
    ))
}

pub async fn revoke(user: Authenticated<User>, Params(permission_id): Params<u64>) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::DATABASES_MANAGE).await?;

    let Some(permission) = DatabasePermission::query()
        .filter(DatabasePermission::id.eq(permission_id))
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    let database = managed_database(&user, permission.database_id).await?;
    let privilege = permission.privilege.clone();

    if let Some(database_user) = DatabaseUser::query()
        .filter(DatabaseUser::id.eq(permission.database_user_id) & DatabaseUser::tenant_id.eq(database.tenant_id))
        .first()
        .await?
        && let Some(website) = database_website(&database).await?
    {
        queue_database_job(
            &website,
            "database_grant.revoke",
            json!({
                "permission_id": permission.id,
                "database_id": database.id,
                "database_user_id": database_user.id,
                "website_id": website.id,
                "engine": database.engine.as_str(),
                "database": database.name.as_str(),
                "username": database_user.username.as_str(),
                "host": database_user.host.as_str(),
                "privilege": privilege.as_str(),
            }),
        )
        .await?;
    }

    permission.delete().await?;

    audit::record(
        Some(&user),
        "databases.revoked",
        &format!("Revoked '{}' on database '{}'", privilege, database.name),
    )
    .await?;

    Ok(Redirect::to("/databases").with("status", format!("Grant {} was revoked.", privilege)))
}
