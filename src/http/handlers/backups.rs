use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::json;

use crate::config::services::FileManager;
use crate::models::{User, Website, WebsiteBackup, WebsitePolicy};
use crate::support::{access, audit, backups as backup_support, hosting, permissions};

#[laravel::input]
#[validate(authenticated)]
pub struct CreateBackupForm {
    #[serde(default)]
    #[validate(max_length(255))]
    pub name: Option<String>,
}

#[derive(Serialize)]
pub struct BackupRow {
    pub id: u64,
    pub name: String,
    pub status: String,
    pub size_bytes: Option<i64>,
    pub encrypted: bool,
    pub restored_at: Option<String>,
    pub created_at: String,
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

async fn managed_website(user: &User, website_id: u64) -> laravel::Result<Website> {
    access::authorize(user, permissions::BACKUPS_MANAGE).await?;
    let Some(website) = Website::query().filter(Website::id.eq(website_id)).first().await? else {
        return Err(laravel::abort(404));
    };
    if !WebsitePolicy::manage(user, &website).await? {
        return Err(laravel::abort(403));
    }
    Ok(website)
}

async fn managed_backup(user: &User, backup_id: u64) -> laravel::Result<(WebsiteBackup, Website)> {
    let Some(backup) = WebsiteBackup::query()
        .filter(WebsiteBackup::id.eq(backup_id))
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };
    let website = managed_website(user, backup.website_id).await?;
    Ok((backup, website))
}

pub async fn index(user: Authenticated<User>, Params(website_id): Params<u64>) -> laravel::Result<Page> {
    let website = viewable_website(&user, website_id).await?;
    let backups = WebsiteBackup::query()
        .filter(WebsiteBackup::website_id.eq(website.id))
        .order_by(WebsiteBackup::id.desc())
        .get()
        .await?;

    let rows: Vec<BackupRow> = backups
        .into_iter()
        .map(|backup| BackupRow {
            id: backup.id,
            name: backup.name,
            status: backup.status,
            size_bytes: backup.size_bytes,
            encrypted: backup.encrypted,
            restored_at: backup.restored_at.map(|value| value.to_string()),
            created_at: backup.created_at.to_string(),
        })
        .collect();

    Ok(inertia::render(
        "Websites/Backups",
        props! { website => website.id, backups => rows },
    ))
}

pub async fn store(
    config: Section<FileManager>,
    user: Authenticated<User>,
    Params(website_id): Params<u64>,
    Valid(form): Valid<CreateBackupForm>,
) -> laravel::Result<Redirect> {
    let website = managed_website(&user, website_id).await?;
    let name = form
        .name
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| {
            let now: Timestamp = laravel::now().into();
            format!("backup-{}", now.as_second())
        });

    let node_archive = backup_support::node_archive_path(website.id, 0);
    let node_path = website
        .node_id
        .map(|_| node_archive)
        .unwrap_or_else(|| format!("storage/app/backups/websites/{}/pending", website.id));

    let mut backup = create!(WebsiteBackup {
        website_id: website.id,
        name: name.as_str(),
        file_path: node_path,
        size_bytes: None::<i64>,
        checksum: None::<String>,
        encrypted: false,
        status: "pending",
        restored_at: None::<Timestamp>,
    })
    .await?;

    if let Some(_node_id) = website.node_id {
        let archive_path = backup_support::node_archive_path(website.id, backup.id);
        update!(backup { file_path: archive_path.as_str() }).await?;
        hosting::queue_job(
            &website,
            "backup.create",
            json!({
                "backup_id": backup.id,
                "website_id": website.id,
                "root": backup_support::node_site_root(&website),
                "archive_path": archive_path,
            }),
        )
        .await?;
    } else {
        let root = backup_support::local_site_root(&website, config.root.as_deref()).await?;
        let relative_path = format!(
            "storage/app/backups/websites/{}/backup-{}.zip.enc",
            website.id, backup.id
        );
        let destination = backup_support::resolve_backup_path(&relative_path);
        match backup_support::create_local_archive(&root, &destination) {
            Ok((size_bytes, checksum)) => {
                update!(backup {
                    file_path: relative_path.as_str(),
                    size_bytes: Some(size_bytes),
                    checksum: checksum.as_str(),
                    encrypted: true,
                    status: "completed",
                })
                .await?;
            }
            Err(message) => {
                let _ = backup.delete().await;
                return Err(laravel::abort_with(422, message));
            }
        }
    }

    audit::record(
        Some(&user),
        "websites.backup_created",
        &format!("Created backup '{}' for website '{}'", name, website.name),
    )
    .await?;

    Ok(Redirect::to(&format!("/websites/{}/backups", website.id)).with("status", "Backup was created."))
}

pub async fn restore(
    config: Section<FileManager>,
    user: Authenticated<User>,
    Params(backup_id): Params<u64>,
) -> laravel::Result<Redirect> {
    let (mut backup, website) = managed_backup(&user, backup_id).await?;

    if website.node_id.is_some() {
        hosting::queue_job(
            &website,
            "backup.restore",
            json!({
                "backup_id": backup.id,
                "website_id": website.id,
                "root": backup_support::node_site_root(&website),
                "archive_path": backup.file_path,
            }),
        )
        .await?;
    } else {
        let root = backup_support::local_site_root(&website, config.root.as_deref()).await?;
        if let Err(message) = backup_support::restore_local_archive(&backup, &root) {
            return Err(laravel::abort_with(422, message));
        }
        let now: Timestamp = laravel::now().into();
        update!(backup { restored_at: Some(now) }).await?;
    }

    audit::record(
        Some(&user),
        "websites.backup_restored",
        &format!("Restored backup '{}' for website '{}'", backup.name, website.name),
    )
    .await?;

    Ok(Redirect::to(&format!("/websites/{}/backups", website.id)).with("status", "Backup restore started."))
}

pub async fn destroy(user: Authenticated<User>, Params(backup_id): Params<u64>) -> laravel::Result<Redirect> {
    let (backup, website) = managed_backup(&user, backup_id).await?;

    if website.node_id.is_some() {
        hosting::queue_job(
            &website,
            "backup.delete",
            json!({
                "backup_id": backup.id,
                "website_id": website.id,
                "archive_path": backup.file_path,
            }),
        )
        .await?;
    } else {
        let path = backup_support::resolve_backup_path(&backup.file_path);
        let _ = std::fs::remove_file(path);
    }

    let name = backup.name.clone();
    backup.delete().await?;

    audit::record(
        Some(&user),
        "websites.backup_deleted",
        &format!("Deleted backup '{}' for website '{}'", name, website.name),
    )
    .await?;

    Ok(Redirect::to(&format!("/websites/{}/backups", website.id)).with("status", "Backup was deleted."))
}

pub async fn download(
    user: Authenticated<User>,
    Params(backup_id): Params<u64>,
) -> laravel::Result<laravel::http::Response> {
    let (backup, website) = managed_backup(&user, backup_id).await?;
    if website.node_id.is_some() {
        return Err(laravel::abort_with(422, "Download is only available for local backups."));
    }
    let bytes = backup_support::download_bytes(&backup).map_err(|_| laravel::abort(404))?;
    let mut response = laravel::http::Response::new(bytes);
    if let Ok(value) = "application/zip".parse() {
        response.headers_mut().insert("content-type", value);
    }
    if let Ok(value) = format!("attachment; filename=\"{}.zip\"", backup.name.replace('"', "")).parse() {
        response.headers_mut().insert("content-disposition", value);
    }
    Ok(response)
}
