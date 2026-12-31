use app::models::{CronJob, Node, NodeJob, Role, Tenant, User, Website};
use app::support::cron as cron_support;
use app::support::permissions as catalog;
use laravel::model::create;
use laravel::time::Timestamp;
use laravel::testing::prelude::*;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn unique_id() -> u64 {
    let n = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64;
    30_000_000 + (t % 1_000_000_000) + n
}

async fn admin() -> laravel::Result<User> {
    let user = User::factory().create().await?;
    let role = Role::query().filter(Role::name.eq(catalog::ADMIN_ROLE)).first_or_fail().await?;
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

async fn site(user: &User) -> laravel::Result<Website> {
    let id = unique_id();
    let tenant = create!(Tenant {
        parent_id: None,
        name: format!("Cron Tenant {id}"),
        slug: format!("cron-tenant-{id}"),
        owner_id: Some(user.id),
        status: "active",
    })
    .await?;

    let node = create!(Node {
        name: format!("cron-node-{id}"),
        hostname: Some("cron.example.com".to_owned()),
        ip_address: Some("203.0.113.40".to_owned()),
        status: "online",
        last_seen_at: Some(laravel::now()),
    })
    .await?;

    create!(Website {
        tenant_id: tenant.id,
        owner_id: Some(user.id),
        node_id: Some(node.id),
        name: format!("Cron Site {id}"),
        slug: format!("cron-site-{id}"),
        primary_domain: None,
        website_type: "laravel",
        document_root: "public",
        status: "active",
    })
    .await
}

fn last_cron_job(payload: &str) -> serde_json::Value {
    serde_json::from_str(payload).unwrap()
}

#[laravel::test]
async fn cron_jobs_are_created_and_pushed_to_the_node(app: Application) -> laravel::Result<()> {
    let user = admin().await?;
    let website = site(&user).await?;

    app.post(format!("/websites/{}/cron", website.id))
        .acting_as(&user)
        .form([("schedule", "*/5 * * * *"), ("command", "php artisan schedule:run")])
        .await
        .assert_redirect_to(&format!("/websites/{}/cron", website.id));

    let job = CronJob::query()
        .filter(CronJob::website_id.eq(website.id))
        .first_or_fail()
        .await?;
    assert_eq!(job.schedule, "*/5 * * * *");
    assert_eq!(job.command, "php artisan schedule:run");
    assert!(job.enabled);

    let node_jobs = NodeJob::query()
        .filter(NodeJob::node_id.eq(website.node_id.unwrap()) & NodeJob::kind.eq("cron.apply"))
        .get()
        .await?;
    assert_eq!(node_jobs.len(), 1);
    let payload = last_cron_job(node_jobs[0].payload.as_deref().expect("payload"));
    assert_eq!(payload["website_id"].as_u64(), Some(website.id));
    assert_eq!(payload["user"].as_str(), Some("www-data"));
    assert_eq!(payload["entries"][0]["schedule"].as_str(), Some("*/5 * * * *"));
    assert_eq!(payload["entries"][0]["command"].as_str(), Some("php artisan schedule:run"));

    let page = app
        .get(format!("/websites/{}/cron", website.id))
        .acting_as(&user)
        .await
        .assert_inertia();
    assert_eq!(page.prop("jobs.0.schedule").and_then(|value| value.as_str()), Some("*/5 * * * *"));

    Ok(())
}

#[laravel::test]
async fn invalid_cron_inputs_are_rejected(app: Application) -> laravel::Result<()> {
    let user = admin().await?;
    let website = site(&user).await?;

    let page = format!("/websites/{}/cron", website.id);
    app.post(format!("/websites/{}/cron", website.id))
        .acting_as(&user)
        .from(page.as_str())
        .form([("schedule", "* * *"), ("command", "echo hi")])
        .await
        .assert_redirect_back_with_errors(&["schedule"]);

    app.post(format!("/websites/{}/cron", website.id))
        .acting_as(&user)
        .from(page.as_str())
        .form([("schedule", "* * * * *"), ("command", "echo hi\nrm -rf /")])
        .await
        .assert_redirect_back_with_errors(&["command"]);

    assert_eq!(CronJob::query().filter(CronJob::website_id.eq(website.id)).count().await?, 0);
    assert_eq!(
        NodeJob::query()
            .filter(NodeJob::node_id.eq(website.node_id.unwrap()) & NodeJob::kind.eq("cron.apply"))
            .count()
            .await?,
        0
    );

    Ok(())
}

#[laravel::test]
async fn toggling_and_deleting_cron_jobs_resyncs_entries(app: Application) -> laravel::Result<()> {
    let user = admin().await?;
    let website = site(&user).await?;

    app.post(format!("/websites/{}/cron", website.id))
        .acting_as(&user)
        .form([("schedule", "0 2 * * *"), ("command", "php artisan queue:work --once")])
        .await
        .assert_redirect_to(&format!("/websites/{}/cron", website.id));

    let cron = CronJob::query()
        .filter(CronJob::website_id.eq(website.id))
        .first_or_fail()
        .await?;

    app.post(format!("/cron-jobs/{}/toggle", cron.id))
        .acting_as(&user)
        .await
        .assert_redirect_to(&format!("/websites/{}/cron", website.id));
    let cron = CronJob::query().filter(CronJob::id.eq(cron.id)).first_or_fail().await?;
    assert!(!cron.enabled);

    let jobs = NodeJob::query()
        .filter(NodeJob::node_id.eq(website.node_id.unwrap()) & NodeJob::kind.eq("cron.apply"))
        .order_by(NodeJob::id.asc())
        .get()
        .await?;
    assert_eq!(jobs.len(), 2);
    let toggled = last_cron_job(jobs[1].payload.as_deref().expect("payload"));
    assert!(toggled["entries"].as_array().expect("entries").is_empty());

    app.post(format!("/cron-jobs/{}/delete", cron.id))
        .acting_as(&user)
        .await
        .assert_redirect_to(&format!("/websites/{}/cron", website.id));
    assert_eq!(CronJob::query().filter(CronJob::id.eq(cron.id)).count().await?, 0);
    assert_eq!(
        NodeJob::query()
            .filter(NodeJob::node_id.eq(website.node_id.unwrap()) & NodeJob::kind.eq("cron.apply"))
            .count()
            .await?,
        3
    );

    Ok(())
}

#[laravel::test]
async fn other_users_cannot_manage_website_cron_jobs(app: Application) -> laravel::Result<()> {
    let owner = customer().await?;
    let other = customer().await?;
    let website = site(&owner).await?;

    app.post(format!("/websites/{}/cron", website.id))
        .acting_as(&owner)
        .form([("schedule", "* * * * *"), ("command", "echo ok")])
        .await
        .assert_redirect_to(&format!("/websites/{}/cron", website.id));
    let cron = CronJob::query().filter(CronJob::website_id.eq(website.id)).first_or_fail().await?;

    app.post(format!("/websites/{}/cron", website.id))
        .acting_as(&other)
        .form([("schedule", "* * * * *"), ("command", "echo no")])
        .await
        .assert_forbidden();
    app.post(format!("/cron-jobs/{}/toggle", cron.id))
        .acting_as(&other)
        .await
        .assert_forbidden();
    app.post(format!("/cron-jobs/{}/delete", cron.id))
        .acting_as(&other)
        .await
        .assert_forbidden();

    assert_eq!(CronJob::query().filter(CronJob::website_id.eq(website.id)).count().await?, 1);
    Ok(())
}

#[laravel::test]
async fn due_cron_jobs_are_queued_once_and_results_update_last_run_fields(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let user = admin().await?;
    let website = site(&user).await?;
    let node_id = website.node_id.expect("node");

    let due = create!(CronJob {
        website_id: website.id,
        schedule: "* * * * *",
        command: "echo due",
        enabled: true,
        last_run_at: None,
        last_status: None,
    })
    .await?;
    let disabled = create!(CronJob {
        website_id: website.id,
        schedule: "* * * * *",
        command: "echo disabled",
        enabled: false,
        last_run_at: None,
        last_status: None,
    })
    .await?;

    let now: Timestamp = laravel::now().into();
    assert_eq!(cron_support::queue_due_jobs(now).await?, 1);

    let jobs = NodeJob::query()
        .filter(NodeJob::node_id.eq(node_id) & NodeJob::kind.eq("cron.run"))
        .get()
        .await?;
    assert_eq!(jobs.len(), 1);
    let payload = jobs[0].payload.clone().expect("payload");
    let decoded = last_cron_job(&payload);
    assert_eq!(decoded["cron_job_id"].as_u64(), Some(due.id));
    assert_eq!(decoded["website_id"].as_u64(), Some(website.id));
    assert_eq!(decoded["slug"].as_str(), Some(website.slug.as_str()));
    assert_eq!(decoded["user"].as_str(), Some("www-data"));
    assert_eq!(decoded["command"].as_str(), Some("echo due"));
    assert_ne!(decoded["cron_job_id"].as_u64(), Some(disabled.id));

    // A pending run for the same cron job blocks a duplicate for this minute.
    assert_eq!(cron_support::queue_due_jobs(now).await?, 0);

    // A retry leaves the execution fields unchanged.
    cron_support::apply_job_result("cron.run", Some(&payload), false, true).await?;
    let retried = CronJob::query().filter(CronJob::id.eq(due.id)).first_or_fail().await?;
    assert!(retried.last_run_at.is_none());
    assert!(retried.last_status.is_none());

    // A completed job records the run time and completed status.
    cron_support::apply_job_result("cron.run", Some(&payload), true, false).await?;
    let completed = CronJob::query().filter(CronJob::id.eq(due.id)).first_or_fail().await?;
    assert!(completed.last_run_at.is_some());
    assert_eq!(completed.last_status.as_deref(), Some("completed"));

    // A final failure records the run time and failed status.
    let failing = create!(CronJob {
        website_id: website.id,
        schedule: "* * * * *",
        command: "echo fail",
        enabled: true,
        last_run_at: None,
        last_status: None,
    })
    .await?;
    assert_eq!(cron_support::queue_due_jobs(now).await?, 1);
    let failing_payload = serde_json::json!({"cron_job_id": failing.id}).to_string();
    cron_support::apply_job_result("cron.run", Some(&failing_payload), false, false).await?;
    let failed = CronJob::query().filter(CronJob::id.eq(failing.id)).first_or_fail().await?;
    assert!(failed.last_run_at.is_some());
    assert_eq!(failed.last_status.as_deref(), Some("failed"));

    Ok(())
}
