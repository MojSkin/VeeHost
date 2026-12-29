use laravel::model::{create, update};

use crate::models::{CronJob, Database, Process, Website, WebsiteQuota};
use crate::support::billing;

pub const DEFAULT_MAX_DATABASES: i64 = 5;
pub const DEFAULT_MAX_PROCESSES: i64 = 5;
pub const DEFAULT_MAX_CRON_JOBS: i64 = 20;
pub const MAX_LIMIT: i64 = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuotaLimits {
    pub max_databases: i64,
    pub max_processes: i64,
    pub max_cron_jobs: i64,
}

impl Default for QuotaLimits {
    fn default() -> Self {
        Self {
            max_databases: DEFAULT_MAX_DATABASES,
            max_processes: DEFAULT_MAX_PROCESSES,
            max_cron_jobs: DEFAULT_MAX_CRON_JOBS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuotaUsage {
    pub databases: i64,
    pub processes: i64,
    pub cron_jobs: i64,
}

pub fn valid_limit(value: i64) -> bool {
    (0..=MAX_LIMIT).contains(&value)
}

/// Effective limits for a website. A website row overrides plan limits; otherwise the\n/// active subscription plan is used, then the defaults.
pub async fn limits(website_id: u64) -> laravel::Result<QuotaLimits> {
    let row = WebsiteQuota::query()
        .filter(WebsiteQuota::website_id.eq(website_id))
        .first()
        .await?;

    if let Some(quota) = row {
        return Ok(QuotaLimits {
            max_databases: quota.max_databases,
            max_processes: quota.max_processes,
            max_cron_jobs: quota.max_cron_jobs,
        });
    }

    let mut limits = QuotaLimits::default();
    if let Some(website) = Website::query()
        .filter(Website::id.eq(website_id))
        .first()
        .await?
    {
        if let Some(value) = billing::plan_limit_for_tenant(website.tenant_id, billing::RESOURCE_MAX_DATABASES).await? {
            limits.max_databases = value;
        }
        if let Some(value) = billing::plan_limit_for_tenant(website.tenant_id, billing::RESOURCE_MAX_PROCESSES).await? {
            limits.max_processes = value;
        }
        if let Some(value) = billing::plan_limit_for_tenant(website.tenant_id, billing::RESOURCE_MAX_CRON_JOBS).await? {
            limits.max_cron_jobs = value;
        }
    }

    Ok(limits)
}

pub async fn website_limit_reached(tenant_id: u64) -> laravel::Result<bool> {
    let limit = billing::plan_limit_for_tenant(tenant_id, billing::RESOURCE_MAX_WEBSITES)
        .await?
        .unwrap_or(billing::DEFAULT_MAX_WEBSITES);
    let count = Website::query()
        .filter(Website::tenant_id.eq(tenant_id))
        .count()
        .await? as i64;
    Ok(count >= limit)
}

/// Create or update the quota row for a website.
pub async fn set_limits(
    website_id: u64,
    max_databases: i64,
    max_processes: i64,
    max_cron_jobs: i64,
) -> laravel::Result<QuotaLimits> {
    let existing = WebsiteQuota::query()
        .filter(WebsiteQuota::website_id.eq(website_id))
        .first()
        .await?;

    let limits = QuotaLimits {
        max_databases,
        max_processes,
        max_cron_jobs,
    };

    match existing {
        Some(mut quota) => {
            update!(quota {
                max_databases,
                max_processes,
                max_cron_jobs,
            })
            .await?;
        }
        None => {
            create!(WebsiteQuota {
                website_id,
                max_databases,
                max_processes,
                max_cron_jobs,
            })
            .await?;
        }
    }

    Ok(limits)
}

/// Current usage for a website.
pub async fn usage(website_id: u64) -> laravel::Result<QuotaUsage> {
    let databases = Database::query()
        .filter(Database::website_id.eq(website_id))
        .count()
        .await? as i64;
    let processes = Process::query()
        .filter(Process::website_id.eq(website_id))
        .count()
        .await? as i64;
    let cron_jobs = CronJob::query()
        .filter(CronJob::website_id.eq(website_id))
        .count()
        .await? as i64;

    Ok(QuotaUsage {
        databases,
        processes,
        cron_jobs,
    })
}

pub async fn database_limit_reached(website_id: u64) -> laravel::Result<bool> {
    let limits = limits(website_id).await?;
    let usage = usage(website_id).await?;
    Ok(usage.databases >= limits.max_databases)
}

pub async fn process_limit_reached(website_id: u64) -> laravel::Result<bool> {
    let limits = limits(website_id).await?;
    let usage = usage(website_id).await?;
    Ok(usage.processes >= limits.max_processes)
}

pub async fn cron_limit_reached(website_id: u64) -> laravel::Result<bool> {
    let limits = limits(website_id).await?;
    let usage = usage(website_id).await?;
    Ok(usage.cron_jobs >= limits.max_cron_jobs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_are_validated_and_defaults_are_sensible() {
        let defaults = QuotaLimits::default();
        assert!(valid_limit(defaults.max_databases));
        assert!(valid_limit(defaults.max_processes));
        assert!(valid_limit(defaults.max_cron_jobs));
        assert!(valid_limit(0));
        assert!(valid_limit(MAX_LIMIT));
        assert!(!valid_limit(-1));
        assert!(!valid_limit(MAX_LIMIT + 1));
    }
}
