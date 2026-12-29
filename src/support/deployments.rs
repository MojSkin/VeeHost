use laravel::model::{create, update};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use crate::models::{Tenant, Website, WebsiteDeployment, WebsiteRelease};

pub fn release_root(tenant_id: u64, website_id: u64) -> PathBuf {
    PathBuf::from(format!(
        "storage/app/tenants/{}/releases/{}",
        tenant_id, website_id
    ))
}

pub fn version_string() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    let sequence = SEQUENCE.fetch_add(1, Ordering::SeqCst);
    format!("{now}-{sequence}")
}

pub async fn deploy_zip(
    website: &Website,
    tenant: &Tenant,
    zip_path: &str,
) -> laravel::Result<WebsiteRelease> {
    let version = version_string();
    let dir = release_root(tenant.id, website.id).join(&version);
    fs::create_dir_all(&dir).map_err(|e| laravel::abort(500))?;

    // Extract zip
    let file = fs::File::open(zip_path).map_err(|e| laravel::abort(500))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| laravel::abort(500))?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| laravel::abort(500))?;
        let out_path = dir.join(entry.mangled_name());
        if entry.is_dir() {
            fs::create_dir_all(&out_path).map_err(|e| laravel::abort(500))?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent).map_err(|e| laravel::abort(500))?;
            }
            let mut outfile = fs::File::create(&out_path).map_err(|e| laravel::abort(500))?;
            std::io::copy(&mut entry, &mut outfile).map_err(|e| laravel::abort(500))?;
        }
    }

    create_release(website, &version, &dir.to_string_lossy(), None).await
}

pub async fn deploy_git(
    website: &Website,
    tenant: &Tenant,
    repo_url: &str,
) -> laravel::Result<WebsiteRelease> {
    let version = version_string();
    let dir = release_root(tenant.id, website.id).join(&version);
    fs::create_dir_all(dir.parent().unwrap()).map_err(|e| laravel::abort(500))?;

    let status = Command::new("git")
        .args(["clone", "--depth", "1", repo_url, dir.to_str().unwrap()])
        .status()
        .map_err(|e| laravel::abort(500))?;
    if !status.success() {
        return Err(laravel::abort(500));
    }

    let commit = Command::new("git")
        .args(["-C", dir.to_str().unwrap(), "rev-parse", "HEAD"])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_owned());

    create_release(website, &version, &dir.to_string_lossy(), commit).await
}

async fn create_release(
    website: &Website,
    version: &str,
    path: &str,
    commit_hash: Option<String>,
) -> laravel::Result<WebsiteRelease> {
    // mark previous releases inactive
    let releases = WebsiteRelease::query()
        .filter(WebsiteRelease::website_id.eq(website.id))
        .get()
        .await?;
    for mut r in releases {
        if r.status == "active" {
            update!(r { status: "inactive" }).await?;
        }
    }

    let release = create!(WebsiteRelease {
        website_id: website.id,
        version: version,
        path: path,
        commit_hash: commit_hash.as_deref(),
        status: "active",
        deployed_at: Some::<laravel::time::Timestamp>(laravel::now().into()),
    })
    .await?;

    create!(WebsiteDeployment {
        website_id: website.id,
        release_id: Some(release.id),
        method: "zip",
        status: "completed",
        source: Some(path),
        log: None,
        started_at: Some::<laravel::time::Timestamp>(laravel::now().into()),
        finished_at: Some::<laravel::time::Timestamp>(laravel::now().into()),
    })
    .await?;

    Ok(release)
}

pub async fn rollback(
    website: &Website,
    release_id: u64,
) -> laravel::Result<WebsiteRelease> {
    let target = WebsiteRelease::query()
        .filter(WebsiteRelease::id.eq(release_id))
        .filter(WebsiteRelease::website_id.eq(website.id))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;

    let releases = WebsiteRelease::query()
        .filter(WebsiteRelease::website_id.eq(website.id))
        .get()
        .await?;
    for mut r in releases {
        let new_status = if r.id == target.id { "active" } else { "inactive" };
        update!(r { status: new_status }).await?;
    }

    create!(WebsiteDeployment {
        website_id: website.id,
        release_id: Some(target.id),
        method: "rollback",
        status: "completed",
        source: Some(&target.path),
        log: None,
        started_at: Some::<laravel::time::Timestamp>(laravel::now().into()),
        finished_at: Some::<laravel::time::Timestamp>(laravel::now().into()),
    })
    .await?;

    Ok(target)
}
