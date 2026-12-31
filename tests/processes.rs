use app::models::{Node, NodeJob, Role, Tenant, User, Website};
use app::support::permissions as catalog;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn unique_id() -> u64 {
    let n = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64;
    10_000_000 + (t % 1_000_000_000) + n
}

async fn admin() -> laravel::Result<User> {
    let admin = User::factory().create().await?;
    let r = Role::query().filter(Role::name.eq(catalog::ADMIN_ROLE)).first_or_fail().await?;
    admin.roles().attach(r.id).await?;
    Ok(admin)
}

async fn site_with_node(user: &User) -> laravel::Result<Website> {
    let node = create!(Node {
        name: format!("Node {}", user.id),
        hostname: Some("localhost".to_string()),
        ip_address: Some("127.0.0.1".to_string()),
        status: "online",
    })
    .await?;

    site_with_node_for(user, node, None).await
}

async fn site_with_node_id(user: &User, id: u64) -> laravel::Result<Website> {
    let node = create!(Node {
        name: format!("Node {}", id),
        hostname: Some("localhost".to_string()),
        ip_address: Some("127.0.0.1".to_string()),
        status: "online",
    })
    .await?;

    site_with_node_for(user, node, Some(id)).await
}

async fn site_with_node_for(user: &User, node: Node, id: Option<u64>) -> laravel::Result<Website> {
    let suffix = id.unwrap_or_else(unique_id);
    let tenant = create!(Tenant {
        parent_id: None,
        name: format!("Proc Tenant {}", suffix),
        slug: format!("proc-tenant-{}", suffix),
        owner_id: Some(user.id),
        status: "active",
    })
    .await?;

    let site = if let Some(id) = id {
        create!(Website {
            id: id,
            tenant_id: tenant.id,
            owner_id: Some(user.id),
            node_id: Some(node.id),
            name: format!("Proc Site {}", id),
            slug: format!("proc-site-{}", id),
            primary_domain: None,
            website_type: "process-app",
            document_root: "public",
            status: "active",
            upstream_port: Some(3000),
        })
        .await?
    } else {
        create!(Website {
            tenant_id: tenant.id,
            owner_id: Some(user.id),
            node_id: Some(node.id),
            name: format!("Proc Site {}", suffix),
            slug: format!("proc-site-{}", suffix),
            primary_domain: None,
            website_type: "process-app",
            document_root: "public",
            status: "active",
            upstream_port: Some(3000),
        })
        .await?
    };

    Ok(site)
}

#[laravel::test]
async fn process_job_results_update_website_status(app: Application) -> laravel::Result<()> {
    let user = admin().await?;
    let website = site_with_node(&user).await?;
    let payload = json!({ "website_id": website.id }).to_string();

    app::support::databases::apply_job_result("process.start", Some(&payload), true, false).await?;
    assert_eq!(Website::query().filter(Website::id.eq(website.id)).first_or_fail().await?.status, "running");

    app::support::databases::apply_job_result("process.stop", Some(&payload), true, false).await?;
    assert_eq!(Website::query().filter(Website::id.eq(website.id)).first_or_fail().await?.status, "stopped");

    app::support::databases::apply_job_result("process.restart", Some(&payload), true, false).await?;
    assert_eq!(Website::query().filter(Website::id.eq(website.id)).first_or_fail().await?.status, "running");

    app::support::databases::apply_job_result("process.start", Some(&payload), false, false).await?;
    assert_eq!(Website::query().filter(Website::id.eq(website.id)).first_or_fail().await?.status, "failed");

    app::support::databases::apply_job_result("process.stop", Some(&payload), false, false).await?;
    assert_eq!(Website::query().filter(Website::id.eq(website.id)).first_or_fail().await?.status, "failed");

    app::support::databases::apply_job_result("process.restart", Some(&payload), false, true).await?;
    assert_eq!(Website::query().filter(Website::id.eq(website.id)).first_or_fail().await?.status, "pending");

    Ok(())
}

#[laravel::test]
async fn process_create_queues_a_job(app: Application) -> laravel::Result<()> {
    let user = admin().await?;
    let website = site_with_node(&user).await?;

    app.post(format!("/websites/{}/process/create", website.id))
        .acting_as(&user)
        .form([("command", "node server.js")])
        .await
        .assert_redirect_to("/websites");

    let jobs = NodeJob::query()
        .filter(NodeJob::node_id.eq(website.node_id.unwrap()))
        .get()
        .await?;
    assert!(jobs.iter().any(|j| j.kind == "process.create"));

    Ok(())
}

#[laravel::test]
async fn process_start_queues_a_job(app: Application) -> laravel::Result<()> {
    let user = admin().await?;
    let website = site_with_node(&user).await?;

    app.post(format!("/websites/{}/process/start", website.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/websites");

    let jobs = NodeJob::query()
        .filter(NodeJob::node_id.eq(website.node_id.unwrap()))
        .get()
        .await?;
    assert!(jobs.iter().any(|j| j.kind == "process.start"));

    Ok(())
}

#[laravel::test]
async fn process_stop_and_restart_queue_jobs(app: Application) -> laravel::Result<()> {
    let user = admin().await?;
    let website = site_with_node(&user).await?;

    app.post(format!("/websites/{}/process/stop", website.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/websites");

    app.post(format!("/websites/{}/process/restart", website.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/websites");

    let jobs = NodeJob::query()
        .filter(NodeJob::node_id.eq(website.node_id.unwrap()))
        .get()
        .await?;
    assert!(jobs.iter().any(|j| j.kind == "process.stop"));
    assert!(jobs.iter().any(|j| j.kind == "process.restart"));

    Ok(())
}

#[laravel::test]
async fn process_logs_exclude_other_websites_even_with_shared_id_prefix(
    app: Application,
) -> laravel::Result<()> {
    let user = admin().await?;
    let website_id = unique_id();
    let other_website_id = website_id * 10 + 1;
    let website = site_with_node_id(&user, website_id).await?;
    let other = site_with_node_id(&user, other_website_id).await?;
    assert!(other_website_id.to_string().starts_with(&website_id.to_string()));

    let own_job = create!(NodeJob {
        node_id: website.node_id.unwrap(),
        kind: "process.logs",
        payload: Some(json!({ "website_id": website.id }).to_string()),
        output: Some("own logs".to_owned()),
        error: None,
        idempotency_key: Some(format!("own-{}", website.id)),
        signature: None,
        status: "completed",
        max_attempts: 3,
        available_at: None,
        completed_at: None,
        ..
    })
    .await?;

    let other_job = create!(NodeJob {
        node_id: other.node_id.unwrap(),
        kind: "process.logs",
        payload: Some(json!({ "website_id": other.id }).to_string()),
        output: Some("other logs".to_owned()),
        error: None,
        idempotency_key: Some(format!("other-{}", other.id)),
        signature: None,
        status: "completed",
        max_attempts: 3,
        available_at: None,
        completed_at: None,
        ..
    })
    .await?;

    let page = app
        .get(format!("/websites/{}/process/logs", website.id))
        .acting_as(&user)
        .await
        .assert_inertia();
    let logs = page.prop("logs").and_then(|value| value.as_array().cloned()).unwrap_or_default();
    let ids: Vec<u64> = logs
        .iter()
        .filter_map(|log| log.get("id").and_then(|value| value.as_u64()))
        .collect();

    assert!(ids.contains(&own_job.id));
    assert!(!ids.contains(&other_job.id));

    Ok(())
}

#[laravel::test]
async fn process_logs_page_loads(app: Application) -> laravel::Result<()> {
    let user = admin().await?;
    let website = site_with_node(&user).await?;

    app.post(format!("/websites/{}/process/start", website.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/websites");

    app.get(format!("/websites/{}/process/logs", website.id))
        .acting_as(&user)
        .await
        .assert_ok();

    Ok(())
}
