use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{Tenant, User, Website, WebsiteDeployment, WebsiteRelease};
use crate::support::{access, audit, deployments, hosting, permissions};

#[derive(Serialize)]
pub struct ReleaseRow {
    pub id: u64,
    pub version: String,
    pub path: String,
    pub commit_hash: Option<String>,
    pub status: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct DeployZipForm {
    pub zip_file: Option<UploadedFile>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct GitDeployForm {
    #[validate(required, max_length(500))]
    pub repo_url: String,
}

pub async fn index(user: Authenticated<User>, Params(website_id): Params<u64>) -> laravel::Result<Page> {
    access::authorize(&user, permissions::WEBSITES_VIEW).await?;

    let Some(website) = Website::query().filter(Website::id.eq(website_id)).first().await? else {
        return Err(laravel::abort(404));
    };

    if !crate::models::WebsitePolicy::manage(&user, &website).await? {
        return Err(laravel::abort(403));
    }

    let releases = WebsiteRelease::query()
        .filter(WebsiteRelease::website_id.eq(website.id))
        .order_by(WebsiteRelease::id.desc())
        .get()
        .await?;

    let rows: Vec<ReleaseRow> = releases
        .into_iter()
        .map(|r| ReleaseRow {
            id: r.id,
            version: r.version,
            path: r.path,
            commit_hash: r.commit_hash,
            status: r.status,
        })
        .collect();

    Ok(inertia::render("Websites/Releases", props! { website => website.id, releases => rows }))
}

pub async fn deploy_zip(
    user: Authenticated<User>,
    Params(website_id): Params<u64>,
    Valid(form): Valid<DeployZipForm>,
) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::WEBSITES_MANAGE).await?;

    let Some(mut website) = Website::query().filter(Website::id.eq(website_id)).first().await? else {
        return Err(laravel::abort(404));
    };

    if !crate::models::WebsitePolicy::manage(&user, &website).await? {
        return Err(laravel::abort(403));
    }

    let tenant = Tenant::query().filter(Tenant::id.eq(website.tenant_id)).first().await?.unwrap();
    let uploaded_path = if let Some(file) = form.zip_file {
        file.path().to_string_lossy().to_string()
    } else {
        return Err(laravel::abort(400));
    };

    let release = deployments::deploy_zip(&website, &tenant, &uploaded_path).await?;
    let release_path = release.path.clone();
    update!(website { document_root: &release_path }).await?;
    hosting::sync_web_server(&mut website).await?;

    audit::record(Some(&user), "websites.deployed_zip", &format!("Deployed zip release {} for website {}", release.version, website.name)).await?;

    Ok(Redirect::to(&format!("/websites/{}/releases", website.id)).with("status", "Deployment completed."))
}

pub async fn deploy_git(
    user: Authenticated<User>,
    Params(website_id): Params<u64>,
    Valid(form): Valid<GitDeployForm>,
) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::WEBSITES_MANAGE).await?;

    let Some(mut website) = Website::query().filter(Website::id.eq(website_id)).first().await? else {
        return Err(laravel::abort(404));
    };

    if !crate::models::WebsitePolicy::manage(&user, &website).await? {
        return Err(laravel::abort(403));
    }

    let tenant = Tenant::query().filter(Tenant::id.eq(website.tenant_id)).first().await?.unwrap();
    let release = deployments::deploy_git(&website, &tenant, form.repo_url.trim()).await?;
    let release_path = release.path.clone();
    update!(website { document_root: &release_path }).await?;
    hosting::sync_web_server(&mut website).await?;

    audit::record(Some(&user), "websites.deployed_git", &format!("Deployed git release {} for website {}", release.version, website.name)).await?;

    Ok(Redirect::to(&format!("/websites/{}/releases", website.id)).with("status", "Deployment completed."))
}

pub async fn rollback(
    user: Authenticated<User>,
    Params((website_id, release_id)): Params<(u64, u64)>,
) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::WEBSITES_MANAGE).await?;

    let Some(mut website) = Website::query().filter(Website::id.eq(website_id)).first().await? else {
        return Err(laravel::abort(404));
    };

    if !crate::models::WebsitePolicy::manage(&user, &website).await? {
        return Err(laravel::abort(403));
    }

    let release = deployments::rollback(&website, release_id).await?;
    let release_path = release.path.clone();
    update!(website { document_root: &release_path }).await?;
    hosting::sync_web_server(&mut website).await?;

    audit::record(Some(&user), "websites.rollback", &format!("Rolled back to release {} for website {}", release.version, website.name)).await?;

    Ok(Redirect::to(&format!("/websites/{}/releases", website.id)).with("status", "Rollback completed."))
}
