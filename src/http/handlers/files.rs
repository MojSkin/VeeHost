use std::fs;
use std::path::PathBuf;

use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::json;

use crate::config::services::FileManager;
use crate::models::{User, Website, WebsitePolicy, WebsiteRelease};
use crate::support::{access, audit, file_manager, permissions};

#[laravel::query]
#[derive(Default)]
pub struct FileQuery {
    #[default]
    path: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct SaveFile {
    #[validate(required, max_length(1024))]
    path: String,
    #[serde(default)]
    content: String,
}

#[derive(Serialize)]
pub struct FileView {
    pub path: String,
    pub content: String,
    pub size: u64,
    pub editable: bool,
}

async fn viewable_website(user: &User, website_id: u64) -> laravel::Result<Website> {
    access::authorize(user, permissions::WEBSITES_VIEW).await?;

    let Some(website) = Website::query().filter(Website::id.eq(website_id)).first().await? else {
        return Err(laravel::abort(404));
    };

    if !WebsitePolicy::view(user, &website).await? {
        return Err(laravel::abort(403));
    }

    Ok(website)
}

async fn editable_website(user: &User, website_id: u64) -> laravel::Result<Website> {
    access::authorize(user, permissions::WEBSITES_MANAGE).await?;

    let Some(website) = Website::query().filter(Website::id.eq(website_id)).first().await? else {
        return Err(laravel::abort(404));
    };

    if !WebsitePolicy::manage(user, &website).await? {
        return Err(laravel::abort(403));
    }

    Ok(website)
}

async fn active_release_path(website_id: u64) -> laravel::Result<Option<String>> {
    let release = WebsiteRelease::query()
        .filter(WebsiteRelease::website_id.eq(website_id) & WebsiteRelease::status.eq("active"))
        .order_by(WebsiteRelease::id.desc())
        .first()
        .await?;

    Ok(release.map(|row| row.path))
}

fn host_root(config_root: Option<&str>, website: &Website, active_release: Option<&str>) -> String {
    if let Some(base) = config_root.map(str::trim).filter(|value| !value.is_empty()) {
        let mirror = file_manager::host_path(Some(base), &file_manager::site_root(website));
        if std::path::Path::new(&mirror).is_dir() {
            return mirror;
        }
        if let Some(release) = active_release.map(str::trim).filter(|value| !value.is_empty())
            && std::path::Path::new(release).is_dir()
        {
            return release.to_owned();
        }
        return mirror;
    }

    file_manager::host_root(
        None,
        &file_manager::site_root(website),
        active_release,
        &file_manager::local_site_root(website),
    )
}

fn host_path(host_root: &str, relative: &str) -> PathBuf {
    if relative.is_empty() {
        PathBuf::from(host_root)
    } else {
        PathBuf::from(host_root).join(relative)
    }
}

/// Browse a folder or read a text file inside the active release directory.
pub async fn index(
    config: Section<FileManager>,
    user: Authenticated<User>,
    Params(website_id): Params<u64>,
    Query(query): Query<FileQuery>,
) -> laravel::Result<Page> {
    let website = viewable_website(&user, website_id).await?;

    let Some(relative) = file_manager::normalize_relative(&query.path) else {
        return Err(laravel::abort_with(422, "The path is not allowed."));
    };

    if !file_manager::path_allowed(&website, &relative) {
        return Err(laravel::abort_with(403, "This path is not accessible."));
    }

    let logical_root = file_manager::site_root(&website);
    if file_manager::resolve_inside(&logical_root, &relative).is_none() {
        return Err(laravel::abort_with(422, "The path is not allowed."));
    }

    let release = active_release_path(website.id).await?;
    let root = host_root(config.root.as_deref(), &website, release.as_deref());
    let host = host_path(&root, &relative);

    let metadata = match fs::symlink_metadata(&host) {
        Ok(metadata) => Some(metadata),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound && relative.is_empty() => None,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Err(laravel::abort(404)),
        Err(_) => return Err(laravel::abort_with(500, "The file could not be read.")),
    };

    let can_manage = access::has_permission(&user, permissions::WEBSITES_MANAGE).await?;
    let mut entries = Vec::new();
    let mut file = None;

    if let Some(metadata) = metadata {
        if metadata.file_type().is_symlink() {
            return Err(laravel::abort_with(403, "Symbolic links cannot be opened."));
        }

        if metadata.is_dir() {
            entries = file_manager::list_entries(&host.to_string_lossy(), &website, &relative)
                .map_err(|_| laravel::abort_with(500, "The folder could not be read."))?;
        } else if metadata.is_file() {
            if metadata.len() > file_manager::MAX_TEXT_BYTES {
                return Err(laravel::abort_with(422, "This file is too large to edit."));
            }

            let content = fs::read_to_string(&host)
                .map_err(|_| laravel::abort_with(422, "This file is not a readable text file."))?;

            file = Some(FileView {
                path: relative.clone(),
                content,
                size: metadata.len(),
                editable: can_manage,
            });
        } else {
            return Err(laravel::abort(404));
        }
    }

    Ok(inertia::render(
        "Files/Index",
        props! {
            website => json!({
                "id": website.id,
                "name": website.name,
                "slug": website.slug,
            }),
            path => relative,
            entries => entries,
            file => file,
            canManage => can_manage,
        },
    ))
}

/// Save a text file inside the active release directory.
pub async fn write(
    config: Section<FileManager>,
    user: Authenticated<User>,
    Params(website_id): Params<u64>,
    Valid(form): Valid<SaveFile>,
) -> laravel::Result<Redirect> {
    let website = editable_website(&user, website_id).await?;

    let Some(relative) = file_manager::normalize_relative(&form.path) else {
        invalid!(path => "The path is not allowed.");
    };

    if relative.is_empty() {
        invalid!(path => "Choose a file to save.");
    }

    if !file_manager::path_allowed(&website, &relative) {
        invalid!(path => "The path is not allowed.");
    }

    if form.content.len() as u64 > file_manager::MAX_TEXT_BYTES || form.content.contains('\0') {
        invalid!(content => "The file content is not valid.");
    }

    let logical_root = file_manager::site_root(&website);
    if file_manager::resolve_inside(&logical_root, &relative).is_none() {
        invalid!(path => "The path is not allowed.");
    }

    let release = active_release_path(website.id).await?;
    let root = host_root(config.root.as_deref(), &website, release.as_deref());
    let host = host_path(&root, &relative);

    if let Ok(metadata) = fs::symlink_metadata(&host)
        && (metadata.file_type().is_symlink() || metadata.is_dir())
    {
        invalid!(path => "The path is not allowed.");
    }

    let parent_relative = file_manager::parent_relative(&relative);
    let parent_host = host_path(&root, &parent_relative);
    if parent_relative.is_empty() && !parent_host.exists() {
        fs::create_dir_all(&parent_host).map_err(|_| laravel::abort_with(500, "The folder could not be created."))?;
    }

    match fs::metadata(&parent_host) {
        Ok(metadata) if metadata.is_dir() => {}
        _ => invalid!(path => "The parent folder does not exist."),
    }

    fs::write(&host, form.content.as_bytes()).map_err(|_| laravel::abort_with(422, "The file could not be saved."))?;

    audit::record(
        Some(&user),
        "files.saved",
        &format!("Saved file '{}' on website '{}'", relative, website.name),
    )
    .await?;

    let target = if parent_relative.is_empty() {
        format!("/websites/{}/files", website.id)
    } else {
        format!("/websites/{}/files?path={}", website.id, parent_relative)
    };

    Ok(Redirect::to(target).with("status", format!("File {} was saved.", relative)))
}
