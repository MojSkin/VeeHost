use app::models::{Node, NodeJob, Role, Tenant, User, Website};
use app::support::permissions as catalog;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

async fn admin() -> laravel::Result<User> {
    let admin = User::factory().create().await?;
    let r = Role::query().filter(Role::name.eq(catalog::ADMIN_ROLE)).first_or_fail().await?;
    admin.roles().attach(r.id).await?;
    Ok(admin)
}

async fn site_with_node(user: &User) -> laravel::Result<Website> {
    let tenant = create!(Tenant {
        name: format!("Proc Tenant {}", user.id),
        slug: format!("proc-tenant-{}", user.id),
        owner_id: Some(user.id),
        status: "active",
    })
    .await?;

    let node = create!(Node {
        name: format!("Node {}", user.id),
        hostname: Some("localhost".to_string()),
        ip_address: Some("127.0.0.1".to_string()),
        status: "online",
    })
    .await?;

    create!(Website {
        tenant_id: tenant.id,
        owner_id: Some(user.id),
        node_id: Some(node.id),
        name: format!("Proc Site {}", user.id),
        slug: format!("proc-site-{}", user.id),
        primary_domain: None,
        website_type: "process-app",
        document_root: "public",
        status: "active",
        upstream_port: Some(3000),
    })
    .await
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
