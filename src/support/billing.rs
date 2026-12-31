use laravel::model::{create, update};
use laravel::str;
use laravel::time::{Timestamp, ToSpan};

use crate::models::{
    CronJob, Database, Invoice, Payment, Plan, PlanLimit, Process, Subscription, Tenant, UsageRecord, Website,
};
use crate::support::notifications;

pub const RESOURCES: &[&str] = &["max_websites", "max_databases", "max_processes", "max_cron_jobs"];
pub const RESOURCE_MAX_WEBSITES: &str = "max_websites";
pub const RESOURCE_MAX_DATABASES: &str = "max_databases";
pub const RESOURCE_MAX_PROCESSES: &str = "max_processes";
pub const RESOURCE_MAX_CRON_JOBS: &str = "max_cron_jobs";
pub const DEFAULT_MAX_WEBSITES: i64 = 10;
pub const MAX_LIMIT_VALUE: i64 = 1_000_000;

pub fn valid_limit(value: i64) -> bool {
    (0..=MAX_LIMIT_VALUE).contains(&value)
}

pub fn valid_price(cents: i64) -> bool {
    (0..=100_000_000_000_i64).contains(&cents)
}

pub fn valid_currency(currency: &str) -> bool {
    let currency = currency.trim();
    currency.len() == 3 && currency.chars().all(|character| character.is_ascii_uppercase())
}

pub fn valid_cycle(cycle: &str) -> bool {
    matches!(cycle, "monthly" | "yearly")
}

pub async fn plan_limits(plan_id: u64) -> laravel::Result<Vec<PlanLimit>> {
    PlanLimit::query()
        .filter(PlanLimit::plan_id.eq(plan_id))
        .order_by(PlanLimit::resource.asc())
        .get()
        .await
}

pub async fn set_plan_limits(plan_id: u64, limits: &[(&str, i64)]) -> laravel::Result<()> {
    for (resource, limit_value) in limits {
        let existing = PlanLimit::query()
            .filter(PlanLimit::plan_id.eq(plan_id) & PlanLimit::resource.eq(*resource))
            .first()
            .await?;
        match existing {
            Some(mut row) => {
                update!(row { limit_value: *limit_value }).await?;
            }
            None => {
                create!(PlanLimit {
                    plan_id,
                    resource: *resource,
                    limit_value: *limit_value,
                })
                .await?;
            }
        }
    }
    Ok(())
}

/// The tenant's current active subscription and its plan.
pub async fn active_subscription(tenant_id: u64) -> laravel::Result<Option<(Subscription, Plan)>> {
    let subscription = Subscription::query()
        .filter(Subscription::tenant_id.eq(tenant_id) & Subscription::status.eq("active"))
        .order_by(Subscription::id.desc())
        .first()
        .await?;
    let Some(subscription) = subscription else {
        return Ok(None);
    };
    if let Some(ends_at) = subscription.ends_at {
        let now: Timestamp = laravel::now().into();
        if ends_at <= now {
            return Ok(None);
        }
    }
    let Some(plan) = Plan::query()
        .filter(Plan::id.eq(subscription.plan_id))
        .first()
        .await?
    else {
        return Ok(None);
    };
    Ok(Some((subscription, plan)))
}

/// A resource limit from the tenant's active subscription plan, if one is set.
pub async fn plan_limit_for_tenant(tenant_id: u64, resource: &str) -> laravel::Result<Option<i64>> {
    let Some((_, plan)) = active_subscription(tenant_id).await? else {
        return Ok(None);
    };
    Ok(PlanLimit::query()
        .filter(PlanLimit::plan_id.eq(plan.id) & PlanLimit::resource.eq(resource))
        .first()
        .await?
        .map(|row| row.limit_value))
}

pub async fn issue_invoice(
    tenant_id: u64,
    subscription_id: Option<u64>,
    amount_cents: i64,
    currency: &str,
) -> laravel::Result<Invoice> {
    let now: Timestamp = laravel::now().into();
    let due_at = now + ToSpan::hours(7 * 24);
    let number = format!("INV-{}-{}", now.as_second(), str::random(6).to_uppercase());
    create!(Invoice {
        tenant_id,
        subscription_id,
        number: number.as_str(),
        amount_cents,
        currency,
        status: "issued",
        issued_at: now,
        due_at: Some(due_at),
        paid_at: None::<Timestamp>,
    })
    .await
}

/// Start a new active subscription for a tenant and issue its first invoice.
pub async fn subscribe(tenant_id: u64, plan: &Plan) -> laravel::Result<Subscription> {
    let now: Timestamp = laravel::now().into();
    let existing = Subscription::query()
        .filter(Subscription::tenant_id.eq(tenant_id) & Subscription::status.eq("active"))
        .get()
        .await?;
    for mut subscription in existing {
        update!(subscription {
            status: "canceled",
            ends_at: Some(now),
        })
        .await?;
    }

    let mut subscription = create!(Subscription {
        tenant_id,
        plan_id: plan.id,
        status: "active",
        starts_at: now,
        ends_at: None::<Timestamp>,
        price_cents: plan.price_cents,
        currency: plan.currency.as_str(),
    })
    .await?;

    if plan.price_cents > 0 {
        issue_invoice(tenant_id, Some(subscription.id), plan.price_cents, plan.currency.as_str()).await?;
    }

    // Keep the snapshot in sync with the created row.
    subscription.tenant_id = tenant_id;
    Ok(subscription)
}

pub async fn cancel_subscription(tenant_id: u64) -> laravel::Result<usize> {
    let now: Timestamp = laravel::now().into();
    let active = Subscription::query()
        .filter(Subscription::tenant_id.eq(tenant_id) & Subscription::status.eq("active"))
        .get()
        .await?;
    let count = active.len();
    for mut subscription in active {
        update!(subscription {
            status: "canceled",
            ends_at: Some(now),
        })
        .await?;
    }
    Ok(count)
}

/// Mark an invoice paid and record the matching completed payment.
pub async fn mark_invoice_paid(invoice: &mut Invoice, method: &str, reference: Option<&str>) -> laravel::Result<Payment> {
    let now: Timestamp = laravel::now().into();
    let tenant_id = invoice.tenant_id;
    let invoice_number = invoice.number.clone();
    let payment = create!(Payment {
        invoice_id: invoice.id,
        amount_cents: invoice.amount_cents,
        method,
        status: "completed",
        reference,
        paid_at: Some(now),
    })
    .await?;

    update!(invoice {
        status: "paid",
        paid_at: Some(now),
    })
    .await?;

    notifications::notify_tenant_typed(
        tenant_id,
        notifications::TYPE_BILLING,
        "Invoice paid",
        &format!("Invoice {invoice_number} was paid successfully."),
        "success",
        Some("/billing"),
    )
    .await?;

    Ok(payment)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TenantUsage {
    pub websites: i64,
    pub databases: i64,
    pub processes: i64,
    pub cron_jobs: i64,
}

pub async fn usage_counts(tenant_id: u64) -> laravel::Result<TenantUsage> {
    let websites = Website::query()
        .filter(Website::tenant_id.eq(tenant_id))
        .get()
        .await?;
    let databases = Database::query()
        .filter(Database::tenant_id.eq(tenant_id))
        .count()
        .await? as i64;

    let mut processes = 0_i64;
    let mut cron_jobs = 0_i64;
    for website in &websites {
        processes += Process::query()
            .filter(Process::website_id.eq(website.id))
            .count()
            .await? as i64;
        cron_jobs += CronJob::query()
            .filter(CronJob::website_id.eq(website.id))
            .count()
            .await? as i64;
    }

    Ok(TenantUsage {
        websites: websites.len() as i64,
        databases,
        processes,
        cron_jobs,
    })
}

/// Store a usage snapshot for one tenant.
pub async fn record_usage(tenant_id: u64) -> laravel::Result<TenantUsage> {
    let usage = usage_counts(tenant_id).await?;
    let now: Timestamp = laravel::now().into();
    let samples = [
        (RESOURCE_MAX_WEBSITES, usage.websites),
        (RESOURCE_MAX_DATABASES, usage.databases),
        (RESOURCE_MAX_PROCESSES, usage.processes),
        (RESOURCE_MAX_CRON_JOBS, usage.cron_jobs),
    ];
    for (metric, value) in samples {
        create!(UsageRecord {
            tenant_id,
            metric,
            value,
            recorded_at: now,
        })
        .await?;
    }
    Ok(usage)
}

/// Record usage for every tenant. Returns the number of tenants processed.
pub async fn record_all_usage() -> laravel::Result<usize> {
    let tenants = Tenant::query().get().await?;
    let count = tenants.len();
    for tenant in tenants {
        record_usage(tenant.id).await?;
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn billing_input_validation_accepts_sane_values() {
        assert!(valid_limit(0));
        assert!(valid_limit(MAX_LIMIT_VALUE));
        assert!(!valid_limit(-1));
        assert!(!valid_limit(MAX_LIMIT_VALUE + 1));
        assert!(valid_price(0));
        assert!(valid_price(1999));
        assert!(!valid_price(-5));
        assert!(valid_currency("USD"));
        assert!(!valid_currency("usd"));
        assert!(!valid_currency("US"));
        assert!(valid_cycle("monthly"));
        assert!(valid_cycle("yearly"));
        assert!(!valid_cycle("weekly"));
    }
}
