use crate::models::Website;
use crate::support::web_server;

/// Root folder the file manager may touch for a website: the active release directory.
pub fn site_root(website: &Website) -> String {
    format!("{}/current", web_server::site_base_path(website))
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

/// Join a relative path to an absolute POSIX root without escaping it.
pub fn resolve_inside(root: &str, relative: &str) -> Option<String> {
    let root = root.trim_end_matches('/');

    if !root.starts_with('/') || !valid_relative_path(relative) {
        return None;
    }

    let mut parts = Vec::new();
    for segment in relative.trim().split('/') {
        if segment.is_empty() || segment == "." {
            continue;
        }

        if !valid_entry_name(segment) {
            return None;
        }

        parts.push(segment);
    }

    let resolved = if parts.is_empty() {
        root.to_owned()
    } else {
        format!("{root}/{}", parts.join("/"))
    };

    (resolved == root || resolved.starts_with(&format!("{root}/"))).then_some(resolved)
}

/// Files the web server must never expose publicly.
pub fn is_publicly_hidden(name: &str) -> bool {
    name == ".env"
        || name == ".git"
        || name == ".htaccess"
        || name.starts_with(".git")
        || (name.starts_with('.') && name != ".well-known")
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
    }

    #[test]
    fn resolve_inside_keeps_paths_under_root() {
        let root = "/home/veehost/tenants/1/sites/2/current";
        assert_eq!(
            resolve_inside(root, "public/index.php"),
            Some("/home/veehost/tenants/1/sites/2/current/public/index.php".to_owned())
        );
        assert_eq!(resolve_inside(root, "."), Some(root.to_owned()));
        assert_eq!(resolve_inside(root, "../other"), None);
        assert_eq!(resolve_inside("relative-root", "file.txt"), None);
    }

    #[test]
    fn hidden_public_files_are_blocked() {
        assert!(is_publicly_hidden(".env"));
        assert!(is_publicly_hidden(".git"));
        assert!(is_publicly_hidden(".gitignore"));
        assert!(!is_publicly_hidden("index.php"));
        assert!(!is_publicly_hidden(".well-known"));
    }
}
