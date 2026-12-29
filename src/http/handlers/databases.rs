use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{Database, DatabaseConnection, DatabasePermission, DatabaseUser, User, Website, WebsitePolicy};
use crate::support::{access, audit, databases as engines, permissions};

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
pub struct SaveGrant {
    database_user_id: u64,
    #[validate(required, max_length(40))]
    privilege: String,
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

    Ok(Redirect::to("/websites").with(
        "status",
        format!("{} database {} was created.", engines::engine_label(engine), name),
    ))
}

pub async fn destroy(user: Authenticated<User>, Params(database_id): Params<u64>) -> laravel::Result<Redirect> {
    let database = managed_database(&user, database_id).await?;
    let name = database.name.clone();
    let engine = database.engine.clone();
    database.delete().await?;

    audit::record(
        Some(&user),
        "databases.deleted",
        &format!("Deleted {} database '{}'", engines::engine_label(&engine), name),
    )
    .await?;

    Ok(Redirect::to("/websites").with(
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

    create!(DatabaseUser {
        tenant_id: database.tenant_id,
        database_id: Some(database.id),
        username: &username,
        host,
        password_encrypted: password_encrypted.as_deref(),
        status: "active",
    })
    .await?;

    audit::record(
        Some(&user),
        "databases.user_created",
        &format!("Created database user '{}' for database '{}'", username, database.name),
    )
    .await?;

    Ok(Redirect::to("/websites").with("status", format!("Database user {} was created.", username)))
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

    create!(DatabasePermission {
        database_id: database.id,
        database_user_id: database_user.id,
        privilege: &privilege,
    })
    .await?;

    audit::record(
        Some(&user),
        "databases.granted",
        &format!(
            "Granted '{}' on database '{}' to user '{}'",
            privilege, database.name, database_user.username
        ),
    )
    .await?;

    Ok(Redirect::to("/websites").with(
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
    permission.delete().await?;

    audit::record(
        Some(&user),
        "databases.revoked",
        &format!("Revoked '{}' on database '{}'", privilege, database.name),
    )
    .await?;

    Ok(Redirect::to("/websites").with("status", format!("Grant {} was revoked.", privilege)))
}
