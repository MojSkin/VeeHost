use app::models::{Invoice, Payment, Plan, PlanLimit, Role, Subscription, Tenant, User, Website};
use app::support::permissions as catalog;
use laravel::model::create;
use laravel::testing::prelude::*;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn unique_id() -> u64 {
    let n = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64;
    70_000_000 + (t % 1_000_000_000) + n
}

async fn admin() -> laravel::Result<User> {
    let user = User::factory().create().await?;
    let role = Role::query()
        .filter(Role::name.eq(catalog::ADMIN_ROLE))
        .first_or_fail()
        .await?;
    user.roles().attach(role.id).await?;
    Ok(user)
}

async fn customer() -> laravel::Result<User> {
    let user = User::factory().create().await?;
    let role = Role::query()
        .filter(Role::name.eq(catalog::CUSTOMER_ROLE))
        .first_or_fail()
        .await?;
    user.roles().attach(role.id).await?;
    Ok(user)
}

async fn create_plan(app: &Application, admin: &User, suffix: u64) -> laravel::Result<Plan> {
    let slug = format!("starter-{suffix}");
    app.post("/admin/plans")
        .acting_as(admin)
        .form([
            ("name", "Starter"),
            ("slug", slug.as_str()),
            ("description", "Small sites"),
            ("price_cents", "1900"),
            ("currency", "USD"),
            ("billing_cycle", "monthly"),
            ("max_websites", "2"),
            ("max_databases", "1"),
            ("max_processes", "1"),
            ("max_cron_jobs", "1"),
        ])
        .await
        .assert_redirect_to("/admin/billing");
    Plan::query().filter(Plan::slug.eq(slug)).first_or_fail().await
}

#[laravel::test]
async fn admins_create_update_and_validate_hosting_plans(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let suffix = unique_id();
    let plan = create_plan(&app, &admin, suffix).await?;
    assert_eq!(plan.price_cents, 1900);
    assert_eq!(plan.currency, "USD");
    assert_eq!(plan.status, "active");

    let limits = PlanLimit::query()
        .filter(PlanLimit::plan_id.eq(plan.id))
        .get()
        .await?;
    assert_eq!(limits.len(), 4);
    assert!(limits.iter().any(|row| row.resource == "max_websites" && row.limit_value == 2));

    app.get("/admin/billing")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Billing")
        .has_count("plans", 1);

    app.post(format!("/admin/plans/{}/update", plan.id))
        .acting_as(&admin)
        .form([
            ("name", "Starter Plus"),
            ("slug", format!("starter-plus-{suffix}").as_str()),
            ("price_cents", "2500"),
            ("currency", "USD"),
            ("billing_cycle", "yearly"),
            ("max_websites", "4"),
            ("max_databases", "2"),
            ("max_processes", "3"),
            ("max_cron_jobs", "5"),
            ("status", "active"),
        ])
        .await
        .assert_redirect_to("/admin/billing");
    let plan = Plan::query().filter(Plan::id.eq(plan.id)).first_or_fail().await?;
    assert_eq!(plan.name, "Starter Plus");
    assert_eq!(plan.price_cents, 2500);
    assert_eq!(plan.billing_cycle, "yearly");
    assert_eq!(
        app::support::billing::plan_limit_for_tenant(0, "max_websites").await?,
        None
    );
    let websites_limit = PlanLimit::query()
        .filter(PlanLimit::plan_id.eq(plan.id) & PlanLimit::resource.eq("max_websites"))
        .first_or_fail()
        .await?;
    assert_eq!(websites_limit.limit_value, 4);

    app.post("/admin/plans")
        .acting_as(&admin)
        .from("/admin/billing")
        .form([
            ("name", "Broken"),
            ("slug", format!("broken-{suffix}").as_str()),
            ("price_cents", "100"),
            ("currency", "usd"),
            ("billing_cycle", "monthly"),
            ("max_websites", "2"),
            ("max_databases", "1"),
            ("max_processes", "1"),
            ("max_cron_jobs", "1"),
        ])
        .await
        .assert_redirect_back_with_errors(&["currency"]);

    app.post(format!("/admin/plans/{}/delete", plan.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/billing");
    assert_eq!(Plan::query().filter(Plan::id.eq(plan.id)).count().await?, 0);
    assert_eq!(PlanLimit::query().filter(PlanLimit::plan_id.eq(plan.id)).count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn subscriptions_invoices_and_plan_limits_apply_to_customers(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let customer = customer().await?;
    let plan = create_plan(&app, &admin, unique_id()).await?;

    let req = app
        .post("/billing/subscribe")
        .acting_as(&customer)
        .form([("plan_id", plan.id.to_string().as_str())]);
    req.await.assert_redirect_to("/billing");

    let tenant = Tenant::query()
        .filter(Tenant::slug.eq(format!("user-{}", customer.id)))
        .first_or_fail()
        .await?;
    let subscription = Subscription::query()
        .filter(Subscription::tenant_id.eq(tenant.id))
        .first_or_fail()
        .await?;
    assert_eq!(subscription.status, "active");
    assert_eq!(subscription.plan_id, plan.id);
    assert_eq!(subscription.price_cents, 1900);

    let invoices = Invoice::query()
        .filter(Invoice::tenant_id.eq(tenant.id))
        .get()
        .await?;
    assert_eq!(invoices.len(), 1);
    assert_eq!(invoices[0].status, "issued");
    assert_eq!(invoices[0].amount_cents, 1900);

    let response = app.get("/billing").acting_as(&customer).await;
    let page = response.assert_inertia();
    page.component("Billing/Index");
    assert_eq!(page.prop("currentPlan.name").and_then(|value| value.as_str()), Some("Starter"));
    assert_eq!(page.prop("usage.max_websites").and_then(|value| value.as_i64()), Some(2));

    // The plan website limit is enforced on creation.
    for name in ["First Site", "Second Site"] {
        app.post("/websites")
            .acting_as(&customer)
            .form([
                ("name", name),
                ("website_type", "static"),
                ("document_root", "public"),
            ])
            .await
            .assert_redirect_to("/websites");
    }
    let count = Website::query()
        .filter(Website::tenant_id.eq(tenant.id))
        .count()
        .await?;
    assert_eq!(count, 2);

    app.post("/websites")
        .acting_as(&customer)
        .from("/websites")
        .form([
            ("name", "Third Site"),
            ("website_type", "static"),
            ("document_root", "public"),
        ])
        .await
        .assert_redirect_back_with_errors(&["name"]);
    assert_eq!(
        Website::query()
            .filter(Website::tenant_id.eq(tenant.id))
            .count()
            .await?,
        2
    );

    // Plan limits become the default website quotas, and a website row overrides them.
    let website = Website::query()
        .filter(Website::tenant_id.eq(tenant.id))
        .first_or_fail()
        .await?;
    let limits = app::support::quotas::limits(website.id).await?;
    assert_eq!(limits.max_databases, 1);
    assert_eq!(limits.max_processes, 1);
    assert_eq!(limits.max_cron_jobs, 1);
    app::support::quotas::set_limits(website.id, 9, 8, 7).await?;
    let overridden = app::support::quotas::limits(website.id).await?;
    assert_eq!(overridden.max_databases, 9);
    assert_eq!(overridden.max_processes, 8);
    assert_eq!(overridden.max_cron_jobs, 7);

    // Usage snapshots are stored for every tenant.
    let tenants = app::support::billing::record_all_usage().await?;
    assert!(tenants >= 1);
    assert_eq!(
        app::models::UsageRecord::query()
            .filter(app::models::UsageRecord::tenant_id.eq(tenant.id))
            .count()
            .await?,
        4
    );

    Ok(())
}

#[laravel::test]
async fn admins_manage_invoices_and_customers_cannot_use_admin_billing(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let customer = customer().await?;
    let plan = create_plan(&app, &admin, unique_id()).await?;

    app.post("/billing/subscribe")
        .acting_as(&customer)
        .form([("plan_id", plan.id.to_string().as_str())])
        .await
        .assert_redirect_to("/billing");
    let tenant = Tenant::query()
        .filter(Tenant::slug.eq(format!("user-{}", customer.id)))
        .first_or_fail()
        .await?;
    let invoice = Invoice::query()
        .filter(Invoice::tenant_id.eq(tenant.id))
        .first_or_fail()
        .await?;

    app.get("/admin/billing")
        .acting_as(&customer)
        .await
        .assert_forbidden();

    app.post(format!("/admin/invoices/{}/pay", invoice.id))
        .acting_as(&admin)
        .form([("method", "manual"), ("reference", "BANK-123")])
        .await
        .assert_redirect_to("/admin/billing");

    let invoice = Invoice::query().filter(Invoice::id.eq(invoice.id)).first_or_fail().await?;
    assert_eq!(invoice.status, "paid");
    assert!(invoice.paid_at.is_some());
    let payments = Payment::query()
        .filter(Payment::invoice_id.eq(invoice.id))
        .get()
        .await?;
    assert_eq!(payments.len(), 1);
    assert_eq!(payments[0].status, "completed");
    assert_eq!(payments[0].method, "manual");
    assert_eq!(payments[0].reference.as_deref(), Some("BANK-123"));

    let response = app.get("/billing").acting_as(&customer).await;
    let page = response.assert_inertia();
    assert_eq!(page.prop("invoices.0.status").and_then(|value| value.as_str()), Some("paid"));

    // A plan with an active subscription cannot be deleted.
    app.post(format!("/admin/plans/{}/delete", plan.id))
        .acting_as(&admin)
        .await
        .assert_status(422);

    app.post("/billing/cancel")
        .acting_as(&customer)
        .await
        .assert_redirect_to("/billing");
    let subscription = Subscription::query()
        .filter(Subscription::tenant_id.eq(tenant.id))
        .first_or_fail()
        .await?;
    assert_eq!(subscription.status, "canceled");
    assert!(subscription.ends_at.is_some());

    // After cancellation, quotas fall back to defaults.
    let site = create!(Website {
        tenant_id: tenant.id,
        owner_id: Some(customer.id),
        name: "Billing Site",
        slug: format!("billing-site-{}", unique_id()),
        primary_domain: None,
        website_type: "static",
        document_root: "public",
        status: "pending",
    })
    .await?;
    let limits = app::support::quotas::limits(site.id).await?;
    assert_eq!(limits.max_databases, 5);
    assert_eq!(limits.max_cron_jobs, 20);

    Ok(())
}
