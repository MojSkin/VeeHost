use app::models::{Node, NodeJob, NodeMetric, Role, User, Website};
use app::support::{permissions as catalog, scheduler};
use laravel::model::create;
use laravel::time::{Timestamp, ToSpan};
use laravel::testing::prelude::*;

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

async fn node(name: &str, status: &str, load: Option<i32>) -> laravel::Result<Node> {
    let node = create!(Node {
        name,
        hostname: Some(format!("{name}.example.com")),
        ip_address: Some("203.0.113.50"),
        status,
        last_seen_at: Some(laravel::now()),
    })
    .await?;

    if let Some(load) = load {
        create!(NodeMetric {
            node_id: node.id,
            cpu_percent: Some(load),
            memory_percent: Some(load / 2),
            disk_percent: Some(load / 2),
            load_1: None,
            load_5: None,
            load_15: None,
            recorded_at: laravel::now(),
        })
        .await?;
    }

    Ok(node)
}

#[laravel::test]
async fn new_websites_schedule_onto_the_least_loaded_online_node(app: Application) -> laravel::Result<()> {
    let user = admin().await?;
    let busy = node("sched-busy", "online", Some(90)).await?;
    let quiet = node("sched-quiet", "online", Some(20)).await?;
    let offline = node("sched-offline", "offline", Some(1)).await?;

    assert_eq!(scheduler::choose_node().await?, Some(quiet.id));

    // Without an explicit node, the website is placed on the quiet node.
    app.post("/websites")
        .acting_as(&user)
        .form([
            ("name", "Auto Placed"),
            ("website_type", "static"),
            ("document_root", "public"),
            ("slug", "auto-placed"),
        ])
        .await
        .assert_redirect_to("/websites");

    let website = Website::query()
        .filter(Website::slug.eq("auto-placed"))
        .first_or_fail()
        .await?;
    assert_eq!(website.node_id, Some(quiet.id));
    assert_ne!(website.node_id, Some(offline.id));

    let jobs = NodeJob::query().filter(NodeJob::node_id.eq(quiet.id)).get().await?;
    assert!(!jobs.is_empty());

    // An explicit node is respected.
    app.post("/websites")
        .acting_as(&user)
        .form([
            ("name", "Pinned Site"),
            ("website_type", "static"),
            ("document_root", "public"),
            ("slug", "pinned-site"),
            ("node_id", busy.id.to_string().as_str()),
        ])
        .await
        .assert_redirect_to("/websites");

    let pinned = Website::query()
        .filter(Website::slug.eq("pinned-site"))
        .first_or_fail()
        .await?;
    assert_eq!(pinned.node_id, Some(busy.id));

    Ok(())
}

#[laravel::test]
async fn admins_queue_scheduled_remote_jobs_and_retry_failed_jobs(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let customer = customer().await?;
    let server = node("remote-one", "online", None).await?;

    app.get("/admin/node-jobs").acting_as(&customer).await.assert_forbidden();
    app.post("/admin/node-jobs")
        .acting_as(&customer)
        .form([("node_id", server.id.to_string().as_str()), ("kind", "noop.ping")])
        .await
        .assert_forbidden();

    // Queue a delayed connectivity check.
    let before: Timestamp = laravel::now().into();
    app.post("/admin/node-jobs")
        .acting_as(&admin)
        .from("/admin/node-jobs")
        .form([
            ("node_id", server.id.to_string().as_str()),
            ("kind", "noop.ping"),
            ("delay_minutes", "30"),
        ])
        .await
        .assert_redirect_to("/admin/node-jobs");

    let job = NodeJob::query()
        .filter(NodeJob::node_id.eq(server.id) & NodeJob::kind.eq("noop.ping"))
        .first_or_fail()
        .await?;
    assert_eq!(job.status, "pending");
    assert_eq!(job.payload.as_deref(), Some("{}"));
    let available_at = job.available_at.expect("scheduled time");
    assert!(available_at > before + ToSpan::minutes(29));
    assert!(!scheduler::job_ready(&job.status, job.available_at, before));

    // A disallowed operation is rejected.
    app.post("/admin/node-jobs")
        .acting_as(&admin)
        .from("/admin/node-jobs")
        .form([("node_id", server.id.to_string().as_str()), ("kind", "shell.exec")])
        .await
        .assert_redirect_back_with_errors(&["kind"]);

    // A missing node is rejected.
    app.post("/admin/node-jobs")
        .acting_as(&admin)
        .from("/admin/node-jobs")
        .form([("node_id", "999999"), ("kind", "noop.ping")])
        .await
        .assert_redirect_back_with_errors(&["node_id"]);

    // Immediately queued jobs have no scheduled time.
    app.post("/admin/node-jobs")
        .acting_as(&admin)
        .form([("node_id", server.id.to_string().as_str()), ("kind", "noop.ping")])
        .await
        .assert_redirect_to("/admin/node-jobs");
    let immediate = NodeJob::query()
        .filter(NodeJob::node_id.eq(server.id) & NodeJob::kind.eq("noop.ping"))
        .order_by(NodeJob::id.desc())
        .first_or_fail()
        .await?;
    assert!(immediate.available_at.is_none());
    assert_ne!(immediate.id, job.id);

    let page = app.get("/admin/node-jobs").acting_as(&admin).await.assert_inertia();
    assert_eq!(page.prop("jobs.0.kind").and_then(|value| value.as_str()), Some("noop.ping"));
    assert_eq!(page.prop("jobs.0.node_name").and_then(|value| value.as_str()), Some("remote-one"));
    assert_eq!(page.prop("canManage").and_then(|value| value.as_bool()), Some(true));

    // Retry only works for failed jobs and resets the job.
    app.post(format!("/admin/node-jobs/{}/retry", immediate.id))
        .acting_as(&admin)
        .await
        .assert_status(422);

    let mut failed = create!(NodeJob {
        node_id: server.id,
        kind: "noop.ping",
        payload: Some("{}".to_owned()),
        output: None,
        error: Some("connection lost".to_owned()),
        idempotency_key: Some("failed-1".to_owned()),
        signature: Some("sig".to_owned()),
        status: "failed",
        attempts: 3,
        max_attempts: 3,
        available_at: None,
        completed_at: Some(laravel::now()),
    })
    .await?;
    let failed_id = failed.id;

    app.post(format!("/admin/node-jobs/{failed_id}/retry"))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/node-jobs");

    failed = NodeJob::query().filter(NodeJob::id.eq(failed_id)).first_or_fail().await?;
    assert_eq!(failed.status, "pending");
    assert_eq!(failed.attempts, 0);
    assert!(failed.error.is_none());
    assert!(failed.output.is_none());
    assert!(failed.completed_at.is_none());
    assert!(failed.available_at.is_none());
    assert!(scheduler::job_ready(&failed.status, failed.available_at, laravel::now().into()));

    Ok(())
}
