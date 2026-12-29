use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{NodeJob, User, Website};
use crate::support::{access, audit, hosting, permissions};

#[derive(Serialize)]
pub struct ProcessLogRow {
    pub id: u64,
    pub kind: String,
    pub status: String,
    pub output: Option<String>,
    pub error: Option<String>,
}

pub async fn start(user: Authenticated<User>, Params(website_id): Params<u64>) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::WEBSITES_MANAGE).await?;

    let Some(mut website) = Website::query().filter(Website::id.eq(website_id)).first().await? else {
        return Err(laravel::abort(404));
    };

    if !crate::models::WebsitePolicy::manage(&user, &website).await? {
        return Err(laravel::abort(403));
    }

    hosting::queue_job(&website, "process.start", serde_json::json!({ "website_id": website.id })).await?;
    update!(website { status: "starting" }).await?;

    audit::record(Some(&user), "processes.started", &format!("Started process for '{}'", website.name)).await?;

    Ok(Redirect::to("/websites").with("status", format!("Process for {} is starting.", website.name)))
}

pub async fn stop(user: Authenticated<User>, Params(website_id): Params<u64>) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::WEBSITES_MANAGE).await?;

    let Some(mut website) = Website::query().filter(Website::id.eq(website_id)).first().await? else {
        return Err(laravel::abort(404));
    };

    if !crate::models::WebsitePolicy::manage(&user, &website).await? {
        return Err(laravel::abort(403));
    }

    hosting::queue_job(&website, "process.stop", serde_json::json!({ "website_id": website.id })).await?;
    update!(website { status: "stopping" }).await?;

    audit::record(Some(&user), "processes.stopped", &format!("Stopped process for '{}'", website.name)).await?;

    Ok(Redirect::to("/websites").with("status", format!("Process for {} is stopping.", website.name)))
}

pub async fn restart(user: Authenticated<User>, Params(website_id): Params<u64>) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::WEBSITES_MANAGE).await?;

    let Some(mut website) = Website::query().filter(Website::id.eq(website_id)).first().await? else {
        return Err(laravel::abort(404));
    };

    if !crate::models::WebsitePolicy::manage(&user, &website).await? {
        return Err(laravel::abort(403));
    }

    hosting::queue_job(&website, "process.restart", serde_json::json!({ "website_id": website.id })).await?;
    update!(website { status: "restarting" }).await?;

    audit::record(Some(&user), "processes.restarted", &format!("Restarted process for '{}'", website.name)).await?;

    Ok(Redirect::to("/websites").with("status", format!("Process for {} is restarting.", website.name)))
}

pub async fn logs(user: Authenticated<User>, Params(website_id): Params<u64>) -> laravel::Result<Page> {
    access::authorize(&user, permissions::WEBSITES_VIEW).await?;

    let Some(website) = Website::query().filter(Website::id.eq(website_id)).first().await? else {
        return Err(laravel::abort(404));
    };

    if !crate::models::WebsitePolicy::manage(&user, &website).await? {
        return Err(laravel::abort(403));
    }

    let jobs = if let Some(node_id) = website.node_id {
        NodeJob::query()
            .filter(NodeJob::node_id.eq(node_id))
            .order_by(NodeJob::id.desc())
            .get()
            .await?
    } else {
        vec![]
    };

    let mut rows = Vec::new();
    for job in jobs {
        if !job.kind.starts_with("process.") {
            continue;
        }
        let payload = job.payload.clone().unwrap_or_default();
        if !payload.contains(&format!("\"website_id\": {}", website.id)) && !payload.contains(&format!("\"website_id\":{}", website.id)) {
            continue;
        }
        rows.push(ProcessLogRow {
            id: job.id,
            kind: job.kind,
            status: job.status,
            output: job.output,
            error: job.error,
        });
    }

    Ok(inertia::render("Websites/ProcessLogs", props! { website => website.id, logs => rows }))
}
