use serde_json::json;

use crate::models::{CronJob, Website};
use crate::support::hosting;

/// Basic five-field cron schedule validation (minute hour day-of-month month day-of-week).
pub fn valid_schedule(schedule: &str) -> bool {
    let fields: Vec<&str> = schedule.split_whitespace().collect();
    if fields.len() != 5 {
        return false;
    }

    fields.iter().all(|field| {
        !field.is_empty()
            && field.len() <= 20
            && field
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || matches!(character, '*' | '/' | ',' | '-' | '?'))
    })
}

/// A cron command must be one line and must not contain control characters.
pub fn valid_command(command: &str) -> bool {
    let trimmed = command.trim();
    !trimmed.is_empty()
        && trimmed.len() <= 500
        && !trimmed
            .chars()
            .any(|character| character.is_control() || character == '\0')
}

/// Push the enabled cron jobs of a website to its node.
pub async fn sync_cron_jobs(website: &Website) -> laravel::Result<()> {
    if website.node_id.is_none() {
        return Ok(());
    }

    let jobs = CronJob::query()
        .filter(CronJob::website_id.eq(website.id) & CronJob::enabled.eq(true))
        .order_by(CronJob::id.asc())
        .get()
        .await?;

    let entries: Vec<serde_json::Value> = jobs
        .iter()
        .map(|job| {
            json!({
                "schedule": job.schedule,
                "command": job.command,
            })
        })
        .collect();

    hosting::queue_job(
        website,
        "cron.apply",
        json!({
            "website_id": website.id,
            "slug": website.slug,
            "user": "www-data",
            "entries": entries,
        }),
    )
    .await?;

    Ok(())
}
