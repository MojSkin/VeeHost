use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use laravel::model::update;
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};

use crate::models::{WebsiteBackup, WebsiteRelease};
use crate::support::file_manager;

pub const NODE_ROOT_PREFIX: &str = "/home/veehost/tenants/";
pub const NODE_ARCHIVE_PREFIX: &str = "/home/veehost/backups/";

/// Local storage folder for website backup archives.
pub fn backup_root(website_id: u64) -> PathBuf {
    PathBuf::from(format!("storage/app/backups/websites/{website_id}"))
}

/// Route the active release folder for local backups.
pub async fn local_site_root(website: &crate::models::Website, config_root: Option<&str>) -> laravel::Result<String> {
    let release = WebsiteRelease::query()
        .filter(WebsiteRelease::website_id.eq(website.id) & WebsiteRelease::status.eq("active"))
        .order_by(WebsiteRelease::id.desc())
        .first()
        .await?;

    Ok(file_manager::host_root(
        config_root,
        &file_manager::site_root(website),
        release.as_ref().map(|row| row.path.as_str()),
        &file_manager::local_site_root(website),
    ))
}

/// Logical website root path on a node.
pub fn node_site_root(website: &crate::models::Website) -> String {
    format!(
        "/home/veehost/tenants/{}/sites/{}/current",
        website.tenant_id, website.id
    )
}

/// Archive path kept on the node for a website backup.
pub fn node_archive_path(website_id: u64, backup_id: u64) -> String {
    format!("{NODE_ARCHIVE_PREFIX}{website_id}/backup-{backup_id}.tar.gz")
}

pub fn valid_node_root(path: &str) -> bool {
    path.starts_with(NODE_ROOT_PREFIX) && !path.split('/').any(|segment| segment == "..")
}

pub fn valid_node_archive(path: &str) -> bool {
    path.starts_with(NODE_ARCHIVE_PREFIX) && path.ends_with(".tar.gz") && !path.split('/').any(|segment| segment == "..")
}

fn checksum(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn add_directory(
    zip: &mut zip::ZipWriter<fs::File>,
    root: &Path,
    dir: &Path,
    options: zip::write::SimpleFileOptions,
) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|error| error.to_string())?;
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path).map_err(|error| error.to_string())?;
        if metadata.file_type().is_symlink() {
            continue;
        }
        let relative = path
            .strip_prefix(root)
            .map_err(|error| error.to_string())?
            .to_string_lossy()
            .replace('\\', "/");
        if metadata.is_dir() {
            zip.add_directory(format!("{relative}/"), options)
                .map_err(|error| error.to_string())?;
            add_directory(zip, root, &path, options)?;
        } else if metadata.is_file() {
            zip.start_file(relative, options)
                .map_err(|error| error.to_string())?;
            let mut file = fs::File::open(&path).map_err(|error| error.to_string())?;
            let mut buffer = [0_u8; 16 * 1024];
            loop {
                let read = file.read(&mut buffer).map_err(|error| error.to_string())?;
                if read == 0 {
                    break;
                }
                zip.write_all(&buffer[..read]).map_err(|error| error.to_string())?;
            }
        }
    }
    Ok(())
}

/// Create an encrypted zip archive from a local website folder. Returns `(size_bytes, checksum)`.
pub fn create_local_archive(root: &str, destination: &Path) -> Result<(i64, String), String> {
    let root_path = Path::new(root);
    if !root_path.is_dir() {
        return Err("Website files are not available.".to_owned());
    }
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }

    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let zip_path = destination.with_extension("zip");
    let file = fs::File::create(&zip_path).map_err(|error| error.to_string())?;
    let mut writer = zip::ZipWriter::new(file);
    add_directory(&mut writer, root_path, root_path, options)?;
    writer.finish().map_err(|error| error.to_string())?;

    let bytes = fs::read(&zip_path).map_err(|error| error.to_string())?;
    let size = bytes.len() as i64;
    let checksum = checksum(&bytes);
    let encoded = STANDARD.encode(&bytes);
    let encrypted = laravel::crypt::encrypt_string(&encoded).map_err(|error| error.to_string())?;
    fs::write(destination, encrypted).map_err(|error| error.to_string())?;
    let _ = fs::remove_file(&zip_path);
    Ok((size, checksum))
}

fn archived_zip_bytes(backup: &WebsiteBackup) -> Result<Vec<u8>, String> {
    let path = resolve_backup_path(&backup.file_path);
    let content = fs::read(path).map_err(|error| error.to_string())?;
    let bytes = if backup.encrypted {
        let text = String::from_utf8(content).map_err(|error| error.to_string())?;
        let decoded = laravel::crypt::decrypt_string(&text).map_err(|error| error.to_string())?;
        STANDARD.decode(decoded).map_err(|error| error.to_string())?
    } else {
        content
    };
    if let Some(expected) = backup.checksum.as_deref()
        && checksum(&bytes) != expected
    {
        return Err("The backup checksum does not match.".to_owned());
    }
    Ok(bytes)
}

pub fn resolve_backup_path(file_path: &str) -> PathBuf {
    let path = Path::new(file_path);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(file_path)
    }
}

/// Restore an encrypted local backup archive into the website folder.
pub fn restore_local_archive(backup: &WebsiteBackup, root: &str) -> Result<(), String> {
    let bytes = archived_zip_bytes(backup)?;
    let root_path = Path::new(root);
    fs::create_dir_all(root_path).map_err(|error| error.to_string())?;

    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|error| error.to_string())?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|error| error.to_string())?;
        let Some(relative) = entry.enclosed_name() else {
            return Err("The backup contains an unsafe path.".to_owned());
        };
        let out_path = root_path.join(relative);
        if entry.is_dir() {
            fs::create_dir_all(&out_path).map_err(|error| error.to_string())?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent).map_err(|error| error.to_string())?;
            }
            let mut file = fs::File::create(&out_path).map_err(|error| error.to_string())?;
            std::io::copy(&mut entry, &mut file).map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

/// Read the zip bytes of a local backup for download.
pub fn download_bytes(backup: &WebsiteBackup) -> Result<Vec<u8>, String> {
    archived_zip_bytes(backup)
}

fn payload_u64(payload: Option<&str>, key: &str) -> Option<u64> {
    let value: serde_json::Value = serde_json::from_str(payload?).ok()?;
    value.get(key)?.as_u64()
}

/// Apply a backup node job result to the backup row.
pub async fn apply_job_result(
    kind: &str,
    payload: Option<&str>,
    succeeded: bool,
    retry: bool,
    output: Option<&str>,
) -> laravel::Result<()> {
    if !matches!(kind, "backup.create" | "backup.restore") {
        return Ok(());
    }
    let Some(backup_id) = payload_u64(payload, "backup_id") else {
        return Ok(());
    };
    let Some(mut backup) = WebsiteBackup::query()
        .filter(WebsiteBackup::id.eq(backup_id))
        .first()
        .await?
    else {
        return Ok(());
    };

    if kind == "backup.create" {
        if !succeeded && retry {
            return Ok(());
        }
        let now: Timestamp = laravel::now().into();
        let _ = now;
        if succeeded {
            let size = output
                .and_then(|value| serde_json::from_str::<serde_json::Value>(value).ok())
                .and_then(|value| value.get("size_bytes").and_then(|number| number.as_i64()));
            update!(backup {
                status: "completed",
                size_bytes: size,
            })
            .await?;
        } else {
            update!(backup { status: "failed" }).await?;
        }
        return Ok(());
    }

    if succeeded {
        let now: Timestamp = laravel::now().into();
        update!(backup { restored_at: Some(now) }).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn node_paths_are_restricted_to_veehost_folders() {
        assert!(valid_node_root("/home/veehost/tenants/1/sites/2/current"));
        assert!(!valid_node_root("/home/veehost/tenants/1/../../etc"));
        assert!(!valid_node_root("/etc"));
        assert!(valid_node_archive("/home/veehost/backups/2/backup-3.tar.gz"));
        assert!(!valid_node_archive("/home/veehost/backups/2/backup-3.zip"));
        assert!(!valid_node_archive("/home/veehost/backups/../backup.tar.gz"));
    }
}
