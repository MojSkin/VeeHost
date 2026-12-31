use app::models::{AuditLog, CronJob, Database, Node, NodeJob, Process, Role, Tenant, User, Website, WebsiteQuota};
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
    40_000_000 + (t % 1_000_000_000) + n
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
        name: format!("Quota Tenant {id}"),
        slug: format!("quota-tenant-{id}"),
        owner_id: Some(user.id),
        status: "active",
    })
    .await?;

    let node = create!(Node {
        name: format!("quota-node-{id}"),
        hostname: Some("quota.example.com".to_owned()),
        ip_address: Some("203.0.113.50".to_owned()),
        status: "online",
        last_seen_at: Some(laravel::now()),
    })
    .await?;

    create!(Website {
        tenant_id: tenant.id,
        owner_id: Some(user.id),
        node_id: Some(node.id),
        name: format!("Quota Site {id}"),
        slug: format!("quota-site-{id}"),
        primary_domain: None,
        website_type: "laravel",
        document_root: "public",
        status: "active",
    })
    .await
}

#[laravel::test]
async fn resource_quotas_are_validated_reported_and_saved(app: Application) -> laravel::Result<()> {
    let owner = customer().await?;
    let stranger = customer().await?;
    let website = site(&owner).await?;

    let page = app.get("/websites").acting_as(&owner).await.assert_inertia();
    assert_eq!(
        page.prop("websites.0.quota.max_databases")
            .and_then(|value| value.as_i64()),
        Some(5)
    );
    assert_eq!(
        page.prop("websites.0.quota.max_processes")
            .and_then(|value| value.as_i64()),
        Some(5)
    );
    assert_eq!(
        page.prop("websites.0.quota.max_cron_jobs")
            .and_then(|value| value.as_i64()),
        Some(20)
    );

    let url = format!("/websites/{}/quotas", website.id);
    app.post(&url)
        .acting_as(&owner)
        .from("/websites")
        .form([
            ("max_databases", "1"),
            ("max_processes", "-1"),
            ("max_cron_jobs", "1001"),
        ])
        .await
        .assert_redirect_back_with_errors(&["max_processes", "max_cron_jobs"]);

    assert_eq!(
        WebsiteQuota::query()
            .filter(WebsiteQuota::website_id.eq(website.id))
            .count()
            .await?,
        0
    );

    app.post(&url)
        .acting_as(&owner)
        .form([
            ("max_databases", "1"),
            ("max_processes", "1"),
            ("max_cron_jobs", "1"),
        ])
        .await
        .assert_redirect_to("/websites")
        .assert_session_has("status", format!("Resource quotas for {} were updated.", website.name));

    let quota = WebsiteQuota::query()
        .filter(WebsiteQuota::website_id.eq(website.id))
        .first_or_fail()
        .await?;
    assert_eq!(quota.max_databases, 1);
    assert_eq!(quota.max_processes, 1);
    assert_eq!(quota.max_cron_jobs, 1);

    let audit = AuditLog::query()
        .filter(AuditLog::action.eq("websites.quotas_updated"))
        .get()
        .await?;
    assert_eq!(audit.len(), 1);

    app.post(&url)
        .acting_as(&stranger)
        .form([
            ("max_databases", "9"),
            ("max_processes", "9"),
            ("max_cron_jobs", "9"),
        ])
        .await
        .assert_forbidden();

    let unchanged = WebsiteQuota::query()
        .filter(WebsiteQuota::website_id.eq(website.id))
        .first_or_fail()
        .await?;
    assert_eq!(unchanged.max_databases, 1);
    assert_eq!(unchanged.max_processes, 1);
    assert_eq!(unchanged.max_cron_jobs, 1);

    Ok(())
}

#[laravel::test]
async fn website_limits_block_extra_databases_processes_and_cron_jobs(app: Application) -> laravel::Result<()> {
    let user = customer().await?;
    let website = site(&user).await?;

    app.post(format!("/websites/{}/quotas", website.id))
        .acting_as(&user)
        .form([
            ("max_databases", "1"),
            ("max_processes", "1"),
            ("max_cron_jobs", "1"),
        ])
        .await
        .assert_redirect_to("/websites");

    // Database limit.
    let db_url = format!("/websites/{}/databases", website.id);
    app.post(&db_url)
        .acting_as(&user)
        .form([("name", "app"), ("engine", "postgresql")])
        .await
        .assert_redirect_to("/databases");
    app.post(&db_url)
        .acting_as(&user)
        .from("/databases")
        .form([("name", "shop"), ("engine", "postgresql")])
        .await
        .assert_redirect_back_with_errors(&["name"]);
    assert_eq!(
        Database::query()
            .filter(Database::website_id.eq(website.id))
            .count()
            .await?,
        1
    );
    assert_eq!(
        NodeJob::query()
            .filter(NodeJob::node_id.eq(website.node_id.unwrap()) & NodeJob::kind.eq("database.create"))
            .count()
            .await?,
        1
    );

    // Deleting a database frees its quota slot.
    let database = Database::query()
        .filter(Database::website_id.eq(website.id) & Database::name.eq("app"))
        .first_or_fail()
        .await?;
    app.post(format!("/databases/{}/delete", database.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/databases");
    app.post(&db_url)
        .acting_as(&user)
        .form([("name", "shop"), ("engine", "postgresql")])
        .await
        .assert_redirect_to("/databases");
    assert_eq!(
        Database::query()
            .filter(Database::website_id.eq(website.id))
            .count()
            .await?,
        1
    );

    // Process limit.
    let process_url = format!("/websites/{}/process/create", website.id);
    app.post(&process_url)
        .acting_as(&user)
        .form([("command", "node server.js")])
        .await
        .assert_redirect_to("/websites");
    app.post(&process_url)
        .acting_as(&user)
        .from("/websites")
        .form([("command", "node worker.js")])
        .await
        .assert_redirect_back_with_errors(&["command"]);
    assert_eq!(
        Process::query()
            .filter(Process::website_id.eq(website.id))
            .count()
            .await?,
        1
    );
    let process = Process::query()
        .filter(Process::website_id.eq(website.id))
        .first_or_fail()
        .await?;
    assert_eq!(process.command, "node server.js");
    assert_eq!(process.status, "pending");

    let process_job = NodeJob::query()
        .filter(NodeJob::node_id.eq(website.node_id.unwrap()) & NodeJob::kind.eq("process.create"))
        .first_or_fail()
        .await?;
    let payload: serde_json::Value =
        serde_json::from_str(process_job.payload.as_deref().expect("process payload")).unwrap();
    assert_eq!(payload["process_id"].as_u64(), Some(process.id));
    app::support::databases::apply_job_result("process.create", process_job.payload.as_deref(), true, false).await?;
    let process = Process::query()
        .filter(Process::id.eq(process.id))
        .first_or_fail()
        .await?;
    assert_eq!(process.status, "active");

    // Cron job limit.
    let cron_url = format!("/websites/{}/cron", website.id);
    app.post(&cron_url)
        .acting_as(&user)
        .form([("schedule", "* * * * *"), ("command", "php artisan schedule:run")])
        .await
        .assert_redirect_to(&cron_url);
    app.post(&cron_url)
        .acting_as(&user)
        .from(cron_url.as_str())
        .form([("schedule", "0 2 * * *"), ("command", "php artisan backup:run")])
        .await
        .assert_redirect_back_with_errors(&["schedule"]);
    assert_eq!(
        CronJob::query()
            .filter(CronJob::website_id.eq(website.id))
            .count()
            .await?,
        1
    );

    // Deleting a cron job frees its quota slot.
    let cron = CronJob::query()
        .filter(CronJob::website_id.eq(website.id))
        .first_or_fail()
        .await?;
    app.post(format!("/cron-jobs/{}/delete", cron.id))
        .acting_as(&user)
        .await
        .assert_redirect_to(&cron_url);
    app.post(&cron_url)
        .acting_as(&user)
        .form([("schedule", "0 2 * * *"), ("command", "php artisan backup:run")])
        .await
        .assert_redirect_to(&cron_url);
    assert_eq!(
        CronJob::query()
            .filter(CronJob::website_id.eq(website.id))
            .count()
            .await?,
        1
    );

    let page = app.get("/websites").acting_as(&user).await.assert_inertia();
    assert_eq!(
        page.prop("websites.0.quota.databases")
            .and_then(|value| value.as_i64()),
        Some(1)
    );
    assert_eq!(
        page.prop("websites.0.quota.processes")
            .and_then(|value| value.as_i64()),
        Some(1)
    );
    assert_eq!(
        page.prop("websites.0.quota.cron_jobs")
            .and_then(|value| value.as_i64()),
        Some(1)
    );

    Ok(())
}
