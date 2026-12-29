use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde::Serialize;

use crate::models::{AdminPolicy, Invoice, Plan, PlanLimit, Subscription, Tenant, User};
use crate::support::{access, audit, billing, permissions, web_server};

#[laravel::input]
#[validate(authenticated)]
pub struct PlanForm {
    #[validate(required, max_length(120))]
    pub name: String,
    #[serde(default)]
    #[validate(max_length(120))]
    pub slug: Option<String>,
    #[serde(default)]
    #[validate(max_length(1000))]
    pub description: Option<String>,
    #[serde(default)]
    pub price_cents: i64,
    #[validate(required, max_length(3))]
    pub currency: String,
    #[validate(required, max_length(20))]
    pub billing_cycle: String,
    #[serde(default)]
    pub max_websites: i64,
    #[serde(default)]
    pub max_databases: i64,
    #[serde(default)]
    pub max_processes: i64,
    #[serde(default)]
    pub max_cron_jobs: i64,
    #[serde(default)]
    pub status: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct MarkPaidForm {
    #[serde(default)]
    #[validate(max_length(30))]
    pub method: Option<String>,
    #[serde(default)]
    #[validate(max_length(120))]
    pub reference: Option<String>,
}

#[derive(Serialize)]
pub struct PlanLimitRow {
    pub resource: String,
    pub limit_value: i64,
}

#[derive(Serialize)]
pub struct PlanRow {
    pub id: u64,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub price_cents: i64,
    pub currency: String,
    pub billing_cycle: String,
    pub status: String,
    pub limits: Vec<PlanLimitRow>,
    pub active_subscriptions: usize,
}

#[derive(Serialize)]
pub struct InvoiceRow {
    pub id: u64,
    pub number: String,
    pub tenant: String,
    pub amount_cents: i64,
    pub currency: String,
    pub status: String,
    pub issued_at: String,
    pub due_at: Option<String>,
    pub paid_at: Option<String>,
}

async fn plan_rows() -> laravel::Result<Vec<PlanRow>> {
    let plans = Plan::query().order_by(Plan::id.asc()).get().await?;
    let subscriptions = Subscription::query().filter(Subscription::status.eq("active")).get().await?;
    let mut rows = Vec::with_capacity(plans.len());
    for plan in plans {
        let limits = billing::plan_limits(plan.id).await?;
        let active_subscriptions = subscriptions.iter().filter(|subscription| subscription.plan_id == plan.id).count();
        rows.push(PlanRow {
            id: plan.id,
            name: plan.name,
            slug: plan.slug,
            description: plan.description,
            price_cents: plan.price_cents,
            currency: plan.currency,
            billing_cycle: plan.billing_cycle,
            status: plan.status,
            limits: limits
                .into_iter()
                .map(|row| PlanLimitRow {
                    resource: row.resource,
                    limit_value: row.limit_value,
                })
                .collect(),
            active_subscriptions,
        });
    }
    Ok(rows)
}

async fn invoice_rows() -> laravel::Result<Vec<InvoiceRow>> {
    let invoices = Invoice::query().order_by(Invoice::id.desc()).get().await?;
    let tenants = Tenant::query().get().await?;
    let rows = invoices
        .into_iter()
        .map(|invoice| {
            let tenant = tenants
                .iter()
                .find(|tenant| tenant.id == invoice.tenant_id)
                .map(|tenant| tenant.name.clone())
                .unwrap_or_else(|| format!("Tenant {}", invoice.tenant_id));
            InvoiceRow {
                id: invoice.id,
                number: invoice.number,
                tenant,
                amount_cents: invoice.amount_cents,
                currency: invoice.currency,
                status: invoice.status,
                issued_at: invoice.issued_at.to_string(),
                due_at: invoice.due_at.map(|value| value.to_string()),
                paid_at: invoice.paid_at.map(|value| value.to_string()),
            }
        })
        .collect();
    Ok(rows)
}

async fn require_admin(user: &User) -> laravel::Result<()> {
    user.authorize(AdminPolicy::access, ()).await?;
    access::authorize(user, permissions::BILLING_VIEW).await
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    require_admin(&user).await?;
    let plans = plan_rows().await?;
    let invoices = invoice_rows().await?;

    Ok(inertia::render(
        "Admin/Billing",
        props! {
            plans => plans,
            invoices => invoices,
            canManagePlans => access::has_permission(&user, permissions::PLANS_MANAGE).await?,
            canManageBilling => access::has_permission(&user, permissions::BILLING_MANAGE).await?,
        },
    ))
}

fn validate_plan_form(form: &PlanForm) -> laravel::Result<()> {
    let mut errors = InvalidInput::new();
    if !billing::valid_price(form.price_cents) {
        errors.add("price_cents", "The price must be zero or more.");
    }
    if !billing::valid_currency(&form.currency) {
        errors.add("currency", "The currency must be a three-letter uppercase code.");
    }
    if !billing::valid_cycle(&form.billing_cycle) {
        errors.add("billing_cycle", "The billing cycle must be monthly or yearly.");
    }
    for (resource, value) in [
        ("max_websites", form.max_websites),
        ("max_databases", form.max_databases),
        ("max_processes", form.max_processes),
        ("max_cron_jobs", form.max_cron_jobs),
    ] {
        if !billing::valid_limit(value) {
            errors.add(resource, "The limit must be a non-negative number.");
        }
    }
    if let Some(status) = form.status.as_deref()
        && !matches!(status, "active" | "archived")
    {
        errors.add("status", "The status must be active or archived.");
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }
    Ok(())
}

async fn validate_slug(slug: &str, ignore_id: Option<u64>) -> laravel::Result<()> {
    if !web_server::valid_slug(slug) {
        laravel::validation::invalid!(slug => "The slug may contain lowercase letters, numbers and dashes.");
    }
    let existing = Plan::query().filter(Plan::slug.eq(slug)).first().await?;
    if existing.is_some_and(|plan| Some(plan.id) != ignore_id) {
        laravel::validation::invalid!(slug => "This plan slug is already in use.");
    }
    Ok(())
}

pub async fn store(user: Authenticated<User>, Valid(form): Valid<PlanForm>) -> laravel::Result<Redirect> {
    require_admin(&user).await?;
    access::authorize(&user, permissions::PLANS_MANAGE).await?;
    validate_plan_form(&form)?;

    let slug = form
        .slug
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| web_server::slugify(&form.name));
    validate_slug(&slug, None).await?;

    let status = form.status.as_deref().unwrap_or("active");
    let description = form
        .description
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);

    let plan = create!(Plan {
        name: form.name.trim(),
        slug: slug.as_str(),
        description,
        price_cents: form.price_cents,
        currency: form.currency.trim(),
        billing_cycle: form.billing_cycle.trim(),
        status,
    })
    .await?;

    billing::set_plan_limits(
        plan.id,
        &[
            (billing::RESOURCE_MAX_WEBSITES, form.max_websites),
            (billing::RESOURCE_MAX_DATABASES, form.max_databases),
            (billing::RESOURCE_MAX_PROCESSES, form.max_processes),
            (billing::RESOURCE_MAX_CRON_JOBS, form.max_cron_jobs),
        ],
    )
    .await?;

    audit::record(
        Some(&user),
        "billing.plan_created",
        &format!("Created hosting plan '{}'", plan.name),
    )
    .await?;

    Ok(Redirect::to("/admin/billing").with("status", format!("Plan {} was created.", plan.name)))
}

pub async fn update(
    user: Authenticated<User>,
    Params(plan_id): Params<u64>,
    Valid(form): Valid<PlanForm>,
) -> laravel::Result<Redirect> {
    require_admin(&user).await?;
    access::authorize(&user, permissions::PLANS_MANAGE).await?;
    validate_plan_form(&form)?;

    let Some(mut plan) = Plan::query().filter(Plan::id.eq(plan_id)).first().await? else {
        return Err(laravel::abort(404));
    };

    let slug = form
        .slug
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| plan.slug.clone());
    validate_slug(&slug, Some(plan.id)).await?;

    let status = form
        .status
        .as_deref()
        .map(str::to_owned)
        .unwrap_or_else(|| plan.status.clone());
    let description = form
        .description
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);

    update!(plan {
        name: form.name.trim(),
        slug: slug.as_str(),
        description,
        price_cents: form.price_cents,
        currency: form.currency.trim(),
        billing_cycle: form.billing_cycle.trim(),
        status,
    })
    .await?;

    billing::set_plan_limits(
        plan.id,
        &[
            (billing::RESOURCE_MAX_WEBSITES, form.max_websites),
            (billing::RESOURCE_MAX_DATABASES, form.max_databases),
            (billing::RESOURCE_MAX_PROCESSES, form.max_processes),
            (billing::RESOURCE_MAX_CRON_JOBS, form.max_cron_jobs),
        ],
    )
    .await?;

    audit::record(
        Some(&user),
        "billing.plan_updated",
        &format!("Updated hosting plan '{}'", plan.name),
    )
    .await?;

    Ok(Redirect::to("/admin/billing").with("status", format!("Plan {} was updated.", plan.name)))
}

pub async fn destroy(user: Authenticated<User>, Params(plan_id): Params<u64>) -> laravel::Result<Redirect> {
    require_admin(&user).await?;
    access::authorize(&user, permissions::PLANS_MANAGE).await?;

    let Some(plan) = Plan::query().filter(Plan::id.eq(plan_id)).first().await? else {
        return Err(laravel::abort(404));
    };

    let active = Subscription::query()
        .filter(Subscription::plan_id.eq(plan.id) & Subscription::status.eq("active"))
        .count()
        .await?;
    if active > 0 {
        return Err(laravel::abort_with(422, "Active subscriptions use this plan."));
    }

    let name = plan.name.clone();
    plan.delete().await?;

    audit::record(
        Some(&user),
        "billing.plan_deleted",
        &format!("Deleted hosting plan '{}'", name),
    )
    .await?;

    Ok(Redirect::to("/admin/billing").with("status", format!("Plan {name} was deleted.")))
}

pub async fn pay_invoice(
    user: Authenticated<User>,
    Params(invoice_id): Params<u64>,
    Valid(form): Valid<MarkPaidForm>,
) -> laravel::Result<Redirect> {
    require_admin(&user).await?;
    access::authorize(&user, permissions::BILLING_MANAGE).await?;

    let Some(mut invoice) = Invoice::query().filter(Invoice::id.eq(invoice_id)).first().await? else {
        return Err(laravel::abort(404));
    };
    if invoice.status == "paid" {
        return Ok(Redirect::to("/admin/billing").with("status", "Invoice is already paid."));
    }

    let method = form
        .method
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("manual");
    let reference = form
        .reference
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());

    billing::mark_invoice_paid(&mut invoice, method, reference).await?;

    audit::record(
        Some(&user),
        "billing.invoice_paid",
        &format!("Marked invoice {} as paid", invoice.number),
    )
    .await?;

    Ok(Redirect::to("/admin/billing").with("status", format!("Invoice {} was paid.", invoice.number)))
}

pub async fn plan_limits_for(plan_id: u64) -> laravel::Result<Vec<PlanLimit>> {
    billing::plan_limits(plan_id).await
}
