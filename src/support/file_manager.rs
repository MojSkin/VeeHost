use std::fs;
use std::path::Path;

use serde::Serialize;

use crate::models::Website;
use crate::support::web_server;

/// Maximum size of a text file that can be opened or saved from the file manager.
pub const MAX_TEXT_BYTES: u64 = 1024 * 1024;

/// Root folder the file manager may touch for a website: the active release directory.
pub fn site_root(website: &Website) -> String {
    format!("{}/current", web_server::site_base_path(website))
}

/// Local storage folder for a website when the standard `/home/veehost` layout is not available.
pub fn local_site_root(website: &Website) -> String {
    format!(
        "storage/app/tenants/{}/sites/{}/current",
        website.tenant_id, website.id
    )
}

/// Pick the host folder for a website.
///
/// The configured mirror base wins (tests and local development). Otherwise the standard host
/// layout is used when it exists, then the active local release, then a local storage folder.
pub fn host_root(
    mirror_base: Option<&str>,
    logical_root: &str,
    active_release: Option<&str>,
    local_fallback: &str,
) -> String {
    if let Some(base) = mirror_base.map(str::trim).filter(|value| !value.is_empty()) {
        return host_path(Some(base), logical_root);
    }

    if Path::new(logical_root).is_dir() {
        return logical_root.to_owned();
    }

    if let Some(release) = active_release.map(str::trim).filter(|value| !value.is_empty())
        && Path::new(release).is_dir()
    {
        return release.to_owned();
    }

    local_fallback.to_owned()
}

/// A single file or folder name inside a directory.
pub fn valid_entry_name(name: &str) -> bool {
    let name = name.trim();

    if name.is_empty() || name.len() > 255 || name == "." || name == ".." {
        return false;
    }

    !name.contains('/')
        && !name.contains('\\')
        && !name.contains('\0')
        && !name.chars().any(|character| character.is_control())
}

/// A relative path that stays under a website root.
pub fn valid_relative_path(input: &str) -> bool {
    let trimmed = input.trim();

    if trimmed.len() > 1024 || trimmed.starts_with('/') || trimmed.contains('\\') || trimmed.contains('\0') {
        return false;
    }

    trimmed
        .split('/')
        .all(|segment| segment == "." || valid_entry_name(segment))
}

/// Normalize a relative path to slash-separated segments. Empty input means the root.
pub fn normalize_relative(input: &str) -> Option<String> {
    let trimmed = input.trim();

    if trimmed.is_empty() || trimmed == "." {
        return Some(String::new());
    }

    if !valid_relative_path(trimmed) {
        return None;
    }

    let segments: Vec<&str> = trimmed
        .split('/')
        .filter(|segment| !segment.is_empty() && *segment != ".")
        .collect();

    Some(segments.join("/"))
}

/// Join a relative path to an absolute POSIX root without escaping it.
pub fn resolve_inside(root: &str, relative: &str) -> Option<String> {
    let root = root.trim_end_matches('/');

    if !root.starts_with('/') {
        return None;
    }

    let normalized = normalize_relative(relative)?;
    let resolved = if normalized.is_empty() {
        root.to_owned()
    } else {
        format!("{root}/{normalized}")
    };

    (resolved == root || resolved.starts_with(&format!("{root}/"))).then_some(resolved)
}

/// Parent folder of a normalized relative path. The root path has an empty parent.
pub fn parent_relative(relative: &str) -> String {
    match relative.rsplit_once('/') {
        Some((parent, _)) => parent.to_owned(),
        None => String::new(),
    }
}

/// Map a logical POSIX path to a host path. An optional base mirrors `/home/veehost` for local tests.
pub fn host_path(base: Option<&str>, logical: &str) -> String {
    let Some(base) = base.map(str::trim).filter(|value| !value.is_empty()) else {
        return logical.to_owned();
    };

    format!(
        "{}/{}",
        base.trim_end_matches(['/', '\\']),
        logical.trim_start_matches('/')
    )
}

/// Files the web server must never expose publicly.
pub fn is_publicly_hidden(name: &str) -> bool {
    name == ".env"
        || name == ".git"
        || name == ".htaccess"
        || name.starts_with(".git")
        || (name.starts_with('.') && name != ".well-known")
}

/// Data files that must not sit under the public document root.
pub fn is_private_file_name(name: &str) -> bool {
    if is_publicly_hidden(name) {
        return true;
    }

    let lower = name.to_ascii_lowercase();

    [".sqlite", ".sqlite3", ".db", ".sql", ".bak"]
        .iter()
        .any(|extension| lower.ends_with(extension))
}

/// True when the relative path points to the public document root or a file inside it.
pub fn is_inside_document_root(website: &Website, relative: &str) -> bool {
    let Some(resolved) = resolve_inside(&site_root(website), relative) else {
        return false;
    };

    let document_root = web_server::site_root(website);

    resolved == document_root || resolved.starts_with(&format!("{document_root}/"))
}

/// Policy check for browsing and editing a path: no hidden segments, and private files stay
/// outside the document root.
pub fn path_allowed(website: &Website, relative: &str) -> bool {
    let Some(normalized) = normalize_relative(relative) else {
        return false;
    };

    if normalized
        .split('/')
        .any(|segment| !segment.is_empty() && is_publicly_hidden(segment))
    {
        return false;
    }

    if let Some(name) = normalized.rsplit('/').next().filter(|name| !name.is_empty())
        && is_private_file_name(name)
        && is_inside_document_root(website, &normalized)
    {
        return false;
    }

    true
}

#[derive(Debug, Serialize)]
pub struct DirectoryEntry {
    pub name: String,
    pub path: String,
    pub is_directory: bool,
    pub size: Option<u64>,
    pub modified_at: Option<i64>,
}

/// List a directory, skipping hidden files, symlinks, and paths blocked by the file policy.
pub fn list_entries(host_dir: &str, website: &Website, relative_dir: &str) -> std::io::Result<Vec<DirectoryEntry>> {
    let mut entries = Vec::new();

    for item in fs::read_dir(host_dir)? {
        let item = item?;
        let name = item.file_name().to_string_lossy().into_owned();

        if !valid_entry_name(&name) {
            continue;
        }

        let entry_path = if relative_dir.is_empty() {
            name.clone()
        } else {
            format!("{relative_dir}/{name}")
        };

        if !path_allowed(website, &entry_path) {
            continue;
        }

        let Ok(file_type) = item.file_type() else {
            continue;
        };

        if file_type.is_symlink() {
            continue;
        }

        let is_directory = file_type.is_dir();
        if !is_directory && !file_type.is_file() {
            continue;
        }

        let metadata = item.metadata().ok();
        let size = if is_directory {
            None
        } else {
            metadata.as_ref().map(|meta| meta.len())
        };
        let modified_at = metadata
            .as_ref()
            .and_then(|meta| meta.modified().ok())
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|duration| duration.as_secs() as i64);

        entries.push(DirectoryEntry {
            name,
            path: entry_path,
            is_directory,
            size,
            modified_at,
        });
    }

    entries.sort_by(|left, right| {
        right
            .is_directory
            .cmp(&left.is_directory)
            .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
    });

    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_paths_reject_traversal() {
        assert!(valid_entry_name("index.php"));
        assert!(!valid_entry_name(".."));
        assert!(!valid_entry_name("a/b"));
        assert!(!valid_entry_name(""));

        assert!(valid_relative_path("public/assets/app.css"));
        assert!(valid_relative_path("./public"));
        assert!(!valid_relative_path("../etc/passwd"));
        assert!(!valid_relative_path("/etc/passwd"));
        assert!(!valid_relative_path("public/../../secret"));
        assert!(!valid_relative_path("a\\b"));

        assert_eq!(normalize_relative(""), Some(String::new()));
        assert_eq!(normalize_relative("./public//assets/"), None);
        assert_eq!(normalize_relative("./public/assets"), Some("public/assets".to_owned()));
        assert_eq!(normalize_relative("../secret"), None);
    }

    #[test]
    fn resolve_inside_keeps_paths_under_root() {
        let root = "/home/veehost/tenants/1/sites/2/current";
        assert_eq!(
            resolve_inside(root, "public/index.php"),
            Some("/home/veehost/tenants/1/sites/2/current/public/index.php".to_owned())
        );
        assert_eq!(resolve_inside(root, "."), Some(root.to_owned()));
        assert_eq!(resolve_inside(root, ""), Some(root.to_owned()));
        assert_eq!(resolve_inside(root, "../other"), None);
        assert_eq!(resolve_inside("relative-root", "file.txt"), None);
        assert_eq!(parent_relative("public/assets/app.css"), "public/assets");
        assert_eq!(parent_relative("index.html"), "");
    }

    #[test]
    fn hidden_and_private_names_are_recognized() {
        assert!(is_publicly_hidden(".env"));
        assert!(is_publicly_hidden(".git"));
        assert!(is_publicly_hidden(".gitignore"));
        assert!(!is_publicly_hidden("index.php"));
        assert!(!is_publicly_hidden(".well-known"));

        assert!(is_private_file_name("data.sqlite"));
        assert!(is_private_file_name("dump.SQL"));
        assert!(!is_private_file_name("index.php"));
    }

    #[test]
    fn host_root_uses_mirror_release_or_local_fallback() {
        assert_eq!(
            host_root(Some("/tmp/veehost"), "/home/veehost/site", Some("storage/app/release"), "storage/app/local"),
            "/tmp/veehost/home/veehost/site"
        );
        assert_eq!(
            host_root(None, "/definitely/missing/standard/root", Some("."), "storage/app/local"),
            "."
        );
        assert_eq!(
            host_root(None, "/definitely/missing/standard/root", Some("/definitely/missing/release"), "storage/app/local"),
            "storage/app/local"
        );
    }

    #[test]
    fn host_paths_map_under_an_optional_base() {
        assert_eq!(host_path(None, "/home/veehost/site"), "/home/veehost/site");
        assert_eq!(
            host_path(Some("/tmp/veehost/"), "/home/veehost/site"),
            "/tmp/veehost/home/veehost/site"
        );
    }
}
