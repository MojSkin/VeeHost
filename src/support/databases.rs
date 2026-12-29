use laravel::model::update;

use crate::models::{Database, DatabaseBackup, DatabaseUser, Process, Website};
use crate::support::web_server;

/// Database engines supported by the database manager.
pub const ENGINES: &[&str] = &["postgresql", "mysql", "mariadb", "sqlite"];

/// Grant names accepted by the control plane. Engine adapters map them to SQL privileges.
pub const PRIVILEGES: &[&str] = &["all", "read", "write"];

const RESERVED_NAMES: &[&str] = &[
    "postgres",
    "template0",
    "template1",
    "mysql",
    "information_schema",
    "performance_schema",
    "sys",
];

/// Map input aliases to a canonical engine name.
pub fn normalize_engine(input: &str) -> Option<&'static str> {
    match input.trim().to_ascii_lowercase().as_str() {
        "postgres" | "postgresql" => Some("postgresql"),
        "mysql" => Some("mysql"),
        "mariadb" => Some("mariadb"),
        "sqlite" => Some("sqlite"),
        _ => None,
    }
}

pub fn engine_label(engine: &str) -> &str {
    match engine {
        "postgresql" => "PostgreSQL",
        "mysql" => "MySQL",
        "mariadb" => "MariaDB",
        "sqlite" => "SQLite",
        other => other,
    }
}

/// Lowercase identifier used for database and user names.
pub fn valid_identifier(name: &str) -> bool {
    let name = name.trim();
    let mut characters = name.chars();

    let Some(first) = characters.next() else {
        return false;
    };

    name.len() <= 63
        && (first.is_ascii_lowercase() || first == '_')
        && characters.all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '_')
}

pub fn reserved_name(name: &str) -> bool {
    RESERVED_NAMES.contains(&name.trim())
}

pub fn valid_charset(charset: &str) -> bool {
    let charset = charset.trim();

    !charset.is_empty()
        && charset.len() <= 40
        && charset
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
}

pub fn default_charset(engine: &str) -> Option<&'static str> {
    match engine {
        "postgresql" => Some("UTF8"),
        "mysql" | "mariadb" => Some("utf8mb4"),
        _ => None,
    }
}

pub fn default_port(engine: &str) -> Option<i32> {
    match engine {
        "postgresql" => Some(5432),
        "mysql" | "mariadb" => Some(3306),
        _ => None,
    }
}

pub fn connection_defaults(engine: &str) -> (Option<&'static str>, Option<i32>) {
    if engine == "sqlite" {
        (None, None)
    } else {
        (Some("127.0.0.1"), default_port(engine))
    }
}

pub fn supports_server_users(engine: &str) -> bool {
    engine != "sqlite"
}

pub fn valid_privilege(privilege: &str) -> bool {
    PRIVILEGES.contains(&privilege.trim().to_ascii_lowercase().as_str())
}

pub fn valid_user_host(host: &str) -> bool {
    let host = host.trim();

    if host.is_empty() || host.len() > 120 || host.contains('\0') {
        return false;
    }

    host == "%" || host == "localhost" || host.parse::<std::net::IpAddr>().is_ok() || web_server::valid_domain(host)
}

fn payload_u64(payload: Option<&str>, key: &str) -> Option<u64> {
    let raw = payload?;
    let value: serde_json::Value = serde_json::from_str(raw).ok()?;
    value.get(key)?.as_u64()
}

/// After a database node job finishes, sync the database or database user status.
pub async fn apply_job_result(kind: &str, payload: Option<&str>, succeeded: bool, retry: bool) -> laravel::Result<()> {
    let status = if succeeded {
        "active"
    } else if retry {
        "pending"
    } else {
        "failed"
    };

    if matches!(kind, "database.create" | "database_sqlite.create")
        && let Some(database_id) = payload_u64(payload, "database_id")
        && let Some(mut database) = Database::query().filter(Database::id.eq(database_id)).first().await?
    {
        update!(database { status }).await?;
    }

    if matches!(kind, "database_user.create" | "database_user.rotate_password")
        && let Some(database_user_id) = payload_u64(payload, "database_user_id")
        && let Some(mut database_user) = DatabaseUser::query()
            .filter(DatabaseUser::id.eq(database_user_id))
            .first()
            .await?
    {
        update!(database_user { status }).await?;
    }

    if matches!(kind, "database.backup" | "database.export")
        && let Some(backup_id) = payload_u64(payload, "backup_id")
        && let Some(mut backup) = DatabaseBackup::query().filter(DatabaseBackup::id.eq(backup_id)).first().await?
    {
        update!(backup { status }).await?;
    }

    if kind == "process.create"
        && let Some(process_id) = payload_u64(payload, "process_id")
        && let Some(mut process) = Process::query().filter(Process::id.eq(process_id)).first().await?
    {
        update!(process { status }).await?;
    }

    if matches!(kind, "process.start" | "process.stop" | "process.restart")
        && let Some(website_id) = payload_u64(payload, "website_id")
        && let Some(mut website) = Website::query().filter(Website::id.eq(website_id)).first().await?
    {
        let website_status = if succeeded {
            match kind {
                "process.stop" => "stopped",
                _ => "running",
            }
        } else if retry {
            "pending"
        } else {
            "failed"
        };
        update!(website { status: website_status }).await?;
    }

    if kind == "database.restore"
        && let Some(backup_id) = payload_u64(payload, "backup_id")
        && let Some(mut backup) = DatabaseBackup::query().filter(DatabaseBackup::id.eq(backup_id)).first().await?
    {
        if succeeded {
            let now: laravel::time::Timestamp = laravel::now().into();
            update!(backup { restored_at: Some(now) }).await?;
        }
    }

    Ok(())
}

/// Private SQLite file path from the guide site layout. The file is never under `current/public`.
pub fn sqlite_path(tenant_id: u64, website_id: Option<u64>, name: &str) -> String {
    match website_id {
        Some(site_id) => format!("/home/veehost/tenants/{tenant_id}/sites/{site_id}/shared/database/{name}.sqlite"),
        None => format!("/home/veehost/tenants/{tenant_id}/private/databases/{name}.sqlite"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engines_and_aliases_map_to_canonical_names() {
        assert_eq!(normalize_engine("Postgres"), Some("postgresql"));
        assert_eq!(normalize_engine("postgresql"), Some("postgresql"));
        assert_eq!(normalize_engine("MySQL"), Some("mysql"));
        assert_eq!(normalize_engine("mariadb"), Some("mariadb"));
        assert_eq!(normalize_engine("SQLite"), Some("sqlite"));
        assert_eq!(normalize_engine("oracle"), None);
    }

    #[test]
    fn identifiers_charsets_and_privileges_are_validated() {
        assert!(valid_identifier("app_db"));
        assert!(valid_identifier("_private"));
        assert!(!valid_identifier("App DB"));
        assert!(!valid_identifier("../etc"));
        assert!(!valid_identifier("1db"));
        assert!(reserved_name("postgres"));
        assert!(!reserved_name("app_db"));

        assert!(valid_charset("utf8mb4"));
        assert!(!valid_charset("utf8;drop"));
        assert_eq!(default_charset("postgresql"), Some("UTF8"));
        assert_eq!(default_charset("mysql"), Some("utf8mb4"));
        assert_eq!(default_charset("sqlite"), None);

        assert!(valid_privilege("ALL"));
        assert!(valid_privilege("read"));
        assert!(!valid_privilege("superuser"));
    }

    #[test]
    fn sqlite_paths_stay_in_private_tenant_storage() {
        let path = sqlite_path(4, Some(9), "app");
        assert_eq!(path, "/home/veehost/tenants/4/sites/9/shared/database/app.sqlite");
        assert!(!path.contains("/current"));

        let tenant_path = sqlite_path(4, None, "app");
        assert_eq!(tenant_path, "/home/veehost/tenants/4/private/databases/app.sqlite");
    }
}
