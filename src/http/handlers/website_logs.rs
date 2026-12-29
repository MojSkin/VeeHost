use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{NodeJob, User, Website, WebsiteLog, WebsitePolicy};
use crate::support::{access, permissions};

#[derive(Serialize)]
pub struct LogRow {
    pub id: String,
    pub source: String,
    pub level: String,
    pub message: String,
    pub created_at: String,
    pub job_kind: Option<String>,
    pub job_status: Option<String>,
}

pub async fn index(user: Authenticated<User>, Params(website_id): Params<u64>) -> laravel::Result<Page> {
    access::authorize(&user, permissions::WEBSITES_VIEW).await?;
    let Some(website) = Website::query().filter(Website::id.eq(website_id)).first().await? else {
        return Err(laravel::abort(404));
    };
    if !WebsitePolicy::view(&user, &website).await? {
        return Err(laravel::abort(403));
    }

    let mut rows = Vec::new();
    let logs = WebsiteLog::query()
        .filter(WebsiteLog::website_id.eq(website.id))
        .order_by(WebsiteLog::id.desc())
        .get()
        .await?;
    for log in logs {
        rows.push(LogRow {
            id: format!("log-{}", log.id),
            source: log.source.unwrap_or_else(|| "website".to_owned()),
            level: log.level,
            message: log.message,
            created_at: log.created_at.map(|value| value.to_string()).unwrap_or_default(),
            job_kind: None,
            job_status: None,
        });
    }

    if let Some(node_id) = website.node_id {
        let jobs = NodeJob::query()
            .filter(NodeJob::node_id.eq(node_id))
            .order_by(NodeJob::id.desc())
            .get()
            .await?;
        for job in jobs {
            let payload_website_id = job
                .payload
                .as_deref()
                .and_then(|payload| serde_json::from_str::<serde_json::Value>(payload).ok())
                .and_then(|value| value.get("website_id").and_then(|id| id.as_u64()));
            if payload_website_id != Some(website.id) {
                continue;
            }
            let message = job
                .error
                .clone()
                .or_else(|| job.output.clone())
                .unwrap_or_else(|| format!("{} {}", job.kind, job.status));
            rows.push(LogRow {
                id: format!("job-{}", job.id),
                source: "node-job".to_owned(),
                level: if job.status == "failed" { "error".to_owned() } else { "info".to_owned() },
                message,
                created_at: job
                    .completed_at
                    .map(|value| value.to_string())
                    .unwrap_or_default(),
                job_kind: Some(job.kind),
                job_status: Some(job.status),
            });
        }
    }

    rows.sort_by(|left, right| right.created_at.cmp(&left.created_at));
    rows.truncate(300);

    Ok(inertia::render(
        "Websites/Logs",
        props! { website => website.id, logs => rows },
    ))
}
