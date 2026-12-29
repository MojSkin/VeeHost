use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{Invoice, Plan, Subscription, User};
use crate::support::{access, audit, billing as billing_support, hosting, permissions};

#[laravel::input]
#[validate(authenticated)]
pub struct SubscribeForm {
    pub plan_id: u64,
}

#[derive(Serialize)]
pub struct PlanOption {
    pub id: u64,
    pub name: String,
    pub description: Option<String>,
    pub price_cents: i64,
    pub currency: String,
    pub billing_cycle: String,
    pub limits: Vec<(String, i64)>,
}

#[derive(Serialize)]
pub struct InvoiceRow {
    pub id: u64,
    pub number: String,
    pub amount_cents: i64,
    pub currency: String,
    pub status: String,
    pub issued_at: String,
    pub due_at: Option<String>,
    pub paid_at: Option<String>,
}

#[derive(Serialize)]
pub struct UsageRow {
    pub websites: i64,
    pub max_websites: i64,
    pub databases: i64,
    pub max_databases: i64,
    pub processes: i64,
    pub max_processes: i64,
    pub cron_jobs: i64,
    pub max_cron_jobs: i64,
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    access::authorize(&user, permissions::BILLING_VIEW).await?;
    let tenant = hosting::personal_tenant(&user).await?;

    let active = billing_support::active_subscription(tenant.id).await?;
    let mut plan_limits: Vec<(String, i64)> = Vec::new();
    let current = active.as_ref().map(|(subscription, plan)| {
        (subscription.clone(), plan.clone())
    });

    if let Some((_, plan)) = &current {
        for limit in billing_support::plan_limits(plan.id).await? {
            plan_limits.push((limit.resource, limit.limit_value));
        }
    }

    let plans = Plan::query()
        .filter(Plan::status.eq("active"))
        .order_by(Plan::price_cents.asc())
        .get()
        .await?;
    let mut plan_options = Vec::new();
    for plan in plans {
        let limits = billing_support::plan_limits(plan.id)
            .await?
            .into_iter()
            .map(|limit| (limit.resource, limit.limit_value))
            .collect();
        plan_options.push(PlanOption {
            id: plan.id,
            name: plan.name,
            description: plan.description,
            price_cents: plan.price_cents,
            currency: plan.currency,
            billing_cycle: plan.billing_cycle,
            limits,
        });
    }

    let usage = billing_support::usage_counts(tenant.id).await?;
    let limit_or_default = |resource: &str, default: i64| -> i64 {
        plan_limits
            .iter()
            .find(|(name, _)| name == resource)
            .map(|(_, value)| *value)
            .unwrap_or(default)
    };
    let usage_row = UsageRow {
        websites: usage.websites,
        max_websites: limit_or_default(billing_support::RESOURCE_MAX_WEBSITES, billing_support::DEFAULT_MAX_WEBSITES),
        databases: usage.databases,
        max_databases: limit_or_default(billing_support::RESOURCE_MAX_DATABASES, 5),
        processes: usage.processes,
        max_processes: limit_or_default(billing_support::RESOURCE_MAX_PROCESSES, 5),
        cron_jobs: usage.cron_jobs,
        max_cron_jobs: limit_or_default(billing_support::RESOURCE_MAX_CRON_JOBS, 20),
    };

    let invoices = Invoice::query()
        .filter(Invoice::tenant_id.eq(tenant.id))
        .order_by(Invoice::id.desc())
        .get()
        .await?;
    let invoice_rows: Vec<InvoiceRow> = invoices
        .into_iter()
        .map(|invoice| InvoiceRow {
            id: invoice.id,
            number: invoice.number,
            amount_cents: invoice.amount_cents,
            currency: invoice.currency,
            status: invoice.status,
            issued_at: invoice.issued_at.to_string(),
            due_at: invoice.due_at.map(|value| value.to_string()),
            paid_at: invoice.paid_at.map(|value| value.to_string()),
        })
        .collect();

    let current_plan = current.as_ref().map(|(subscription, plan)| {
        serde_json::json!({
            "subscription_id": subscription.id,
            "status": subscription.status,
            "plan_id": plan.id,
            "name": plan.name,
            "price_cents": subscription.price_cents,
            "currency": subscription.currency,
            "billing_cycle": plan.billing_cycle,
            "limits": plan_limits.clone(),
        })
    });

    Ok(inertia::render(
        "Billing/Index",
        props! {
            tenant => tenant.id,
            currentPlan => current_plan,
            plans => plan_options,
            usage => usage_row,
            invoices => invoice_rows,
            canManage => access::has_permission(&user, permissions::BILLING_MANAGE).await?,
        },
    ))
}

pub async fn subscribe(user: Authenticated<User>, Valid(form): Valid<SubscribeForm>) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::BILLING_MANAGE).await?;
    let tenant = hosting::personal_tenant(&user).await?;
    let Some(plan) = Plan::query()
        .filter(Plan::id.eq(form.plan_id) & Plan::status.eq("active"))
        .first()
        .await?
    else {
        return Err(laravel::abort_with(422, "The selected plan is not available."));
    };

    billing_support::subscribe(tenant.id, &plan).await?;
    audit::record(
        Some(&user),
        "billing.subscribed",
        &format!("Subscribed tenant '{}' to plan '{}'", tenant.name, plan.name),
    )
    .await?;

    Ok(Redirect::to("/billing").with("status", format!("Tenant is now on the {} plan.", plan.name)))
}

pub async fn cancel(user: Authenticated<User>) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::BILLING_MANAGE).await?;
    let tenant = hosting::personal_tenant(&user).await?;
    let canceled = billing_support::cancel_subscription(tenant.id).await?;
    if canceled > 0 {
        audit::record(
            Some(&user),
            "billing.cancelled",
            &format!("Canceled subscription for tenant '{}'", tenant.name),
        )
        .await?;
    }
    let _ = Subscription::query();
    Ok(Redirect::to("/billing").with("status", "Subscription was canceled."))
}
