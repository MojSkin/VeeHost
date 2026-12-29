use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde::Serialize;

use crate::models::{NodeJob, Process, User, Website};
use crate::support::{access, audit, hosting, permissions, quotas};

#[laravel::input]
#[validate(authenticated)]
pub struct CreateProcessForm {
    #[validate(required, max_length(500))]
    pub command: String,
}

#[derive(Serialize)]
pub struct ProcessLogRow {
    pub id: u64,
    pub kind: String,
    pub status: String,
    pub output: Option<String>,
    pub error: Option<String>,
}

pub async fn create(
    user: Authenticated<User>,
    Params(website_id): Params<u64>,
    Valid(form): Valid<CreateProcessForm>,
) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::WEBSITES_MANAGE).await?;

    let Some(mut website) = Website::query().filter(Website::id.eq(website_id)).first().await? else {
        return Err(laravel::abort(404));
    };

    if !crate::models::WebsitePolicy::manage(&user, &website).await? {
        return Err(laravel::abort(403));
    }

    let command = form.command.trim();
    let mut errors = InvalidInput::new();
    if command.is_empty() {
        errors.add("command", "The command field is required.");
    }
    if errors.is_empty() && quotas::process_limit_reached(website.id).await? {
        errors.add("command", "The website has reached its process limit.");
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }

    let queued = website.node_id.is_some();
    let process = create!(Process {
        website_id: website.id,
        command,
        status: if queued { "pending" } else { "created" },
    })
    .await?;

    hosting::queue_job(&website, "process.create", serde_json::json!({
        "website_id": website.id,
        "process_id": process.id,
        "command": command,
    }))
    .await?;
    update!(website { status: "created" }).await?;

    audit::record(Some(&user), "processes.created", &format!("Created process for '{}'", website.name)).await?;

    Ok(Redirect::to("/websites").with("status", format!("Process for {} was created.", website.name)))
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
        let payload_website_id = job
            .payload
            .as_deref()
            .and_then(|payload| serde_json::from_str::<serde_json::Value>(payload).ok())
            .and_then(|value| value.get("website_id").and_then(|id| id.as_u64()));
        if payload_website_id != Some(website.id) {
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
