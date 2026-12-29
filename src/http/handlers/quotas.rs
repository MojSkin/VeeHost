use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::models::{User, Website, WebsitePolicy};
use crate::support::{access, audit, permissions, quotas as quota_support};

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateQuotaForm {
    #[serde(default)]
    pub max_databases: Option<i64>,
    #[serde(default)]
    pub max_processes: Option<i64>,
    #[serde(default)]
    pub max_cron_jobs: Option<i64>,
}

pub async fn update(
    user: Authenticated<User>,
    Params(website_id): Params<u64>,
    Valid(form): Valid<UpdateQuotaForm>,
) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::WEBSITES_MANAGE).await?;

    let Some(website) = Website::query().filter(Website::id.eq(website_id)).first().await? else {
        return Err(laravel::abort(404));
    };

    if !WebsitePolicy::manage(&user, &website).await? {
        return Err(laravel::abort(403));
    }

    let current = quota_support::limits(website.id).await?;
    let max_databases = form.max_databases.unwrap_or(current.max_databases);
    let max_processes = form.max_processes.unwrap_or(current.max_processes);
    let max_cron_jobs = form.max_cron_jobs.unwrap_or(current.max_cron_jobs);

    let mut errors = InvalidInput::new();
    if !quota_support::valid_limit(max_databases) {
        errors.add(
            "max_databases",
            "The database limit must be between 0 and 1000.",
        );
    }
    if !quota_support::valid_limit(max_processes) {
        errors.add(
            "max_processes",
            "The process limit must be between 0 and 1000.",
        );
    }
    if !quota_support::valid_limit(max_cron_jobs) {
        errors.add(
            "max_cron_jobs",
            "The cron job limit must be between 0 and 1000.",
        );
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }

    quota_support::set_limits(website.id, max_databases, max_processes, max_cron_jobs).await?;

    audit::record(
        Some(&user),
        "websites.quotas_updated",
        &format!("Updated resource quotas for website '{}'", website.name),
    )
    .await?;

    Ok(Redirect::to("/websites").with(
        "status",
        format!("Resource quotas for {} were updated.", website.name),
    ))
}
