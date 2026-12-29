use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde::Serialize;

use crate::models::{CronJob, User, Website, WebsitePolicy};
use crate::support::{access, audit, cron as cron_support, permissions, quotas};

#[laravel::input]
#[validate(authenticated)]
pub struct SaveCronJobForm {
    pub schedule: String,
    pub command: String,
}

#[derive(Serialize)]
pub struct CronJobRow {
    pub id: u64,
    pub schedule: String,
    pub command: String,
    pub enabled: bool,
    pub last_run_at: Option<String>,
    pub last_status: Option<String>,
}

async fn managed_website(user: &User, website_id: u64, permission: &str) -> laravel::Result<Website> {
    access::authorize(user, permission).await?;

    let Some(website) = Website::query().filter(Website::id.eq(website_id)).first().await? else {
        return Err(laravel::abort(404));
    };

    if !WebsitePolicy::manage(user, &website).await? {
        return Err(laravel::abort(403));
    }

    Ok(website)
}

pub async fn index(user: Authenticated<User>, Params(website_id): Params<u64>) -> laravel::Result<Page> {
    let website = managed_website(&user, website_id, permissions::WEBSITES_VIEW).await?;

    let jobs = CronJob::query()
        .filter(CronJob::website_id.eq(website.id))
        .order_by(CronJob::id.asc())
        .get()
        .await?;
    let rows: Vec<CronJobRow> = jobs
        .into_iter()
        .map(|job| CronJobRow {
            id: job.id,
            schedule: job.schedule,
            command: job.command,
            enabled: job.enabled,
            last_run_at: job.last_run_at.map(|value| value.to_string()),
            last_status: job.last_status,
        })
        .collect();

    Ok(inertia::render(
        "Websites/CronJobs",
        props! { website => website.id, jobs => rows },
    ))
}

pub async fn store(
    user: Authenticated<User>,
    Params(website_id): Params<u64>,
    Valid(form): Valid<SaveCronJobForm>,
) -> laravel::Result<Redirect> {
    let website = managed_website(&user, website_id, permissions::WEBSITES_MANAGE).await?;

    let schedule = form.schedule.trim();
    let command = form.command.trim();
    let mut errors = InvalidInput::new();
    if !cron_support::valid_schedule(schedule) {
        errors.add("schedule", "The schedule must contain five valid cron fields.");
    }
    if !cron_support::valid_command(command) {
        errors.add("command", "The command must be one line and at most 500 characters.");
    }
    if errors.is_empty() && quotas::cron_limit_reached(website.id).await? {
        errors.add("schedule", "The website has reached its cron job limit.");
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }

    create!(CronJob {
        website_id: website.id,
        schedule,
        command,
        enabled: true,
        last_run_at: None::<laravel::time::Timestamp>,
        last_status: None::<String>,
    })
    .await?;

    cron_support::sync_cron_jobs(&website).await?;

    audit::record(
        Some(&user),
        "websites.cron_created",
        &format!("Created cron job on '{}'", website.name),
    )
    .await?;

    Ok(Redirect::to(&format!("/websites/{}/cron", website.id)).with("status", "Cron job was created."))
}

pub async fn toggle(user: Authenticated<User>, Params(cron_id): Params<u64>) -> laravel::Result<Redirect> {
    let Some(mut job) = CronJob::query().filter(CronJob::id.eq(cron_id)).first().await? else {
        return Err(laravel::abort(404));
    };
    let website = managed_website(&user, job.website_id, permissions::WEBSITES_MANAGE).await?;

    let enabled = !job.enabled;
    update!(job { enabled }).await?;
    cron_support::sync_cron_jobs(&website).await?;

    audit::record(
        Some(&user),
        "websites.cron_toggled",
        &format!("Toggled cron job on '{}'", website.name),
    )
    .await?;

    Ok(Redirect::to(&format!("/websites/{}/cron", website.id)).with("status", "Cron job was updated."))
}

pub async fn destroy(user: Authenticated<User>, Params(cron_id): Params<u64>) -> laravel::Result<Redirect> {
    let Some(job) = CronJob::query().filter(CronJob::id.eq(cron_id)).first().await? else {
        return Err(laravel::abort(404));
    };
    let website = managed_website(&user, job.website_id, permissions::WEBSITES_MANAGE).await?;
    job.delete().await?;
    cron_support::sync_cron_jobs(&website).await?;

    audit::record(
        Some(&user),
        "websites.cron_deleted",
        &format!("Deleted cron job on '{}'", website.name),
    )
    .await?;

    Ok(Redirect::to(&format!("/websites/{}/cron", website.id)).with("status", "Cron job was removed."))
}
