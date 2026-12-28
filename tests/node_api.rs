use app::models::{Node, NodeJob};
use laravel::hash;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

async fn register(name: &str, token: &str) -> laravel::Result<Node> {
    let token_hash = hash::make(token).await?;

    create!(Node {
        name,
        hostname: None,
        ip_address: None,
        token_hash: Some(token_hash.as_str().to_owned()),
        status: "pending",
        last_seen_at: None,
    })
    .await
}

async fn queue_job(node_id: u64, kind: &str) -> laravel::Result<NodeJob> {
    create!(NodeJob {
        node_id,
        kind,
        payload: Some("{}".to_owned()),
        output: None,
        status: "pending",
        available_at: None,
        completed_at: None,
        ..
    })
    .await
}

#[laravel::test]
async fn heartbeat_requires_valid_node_credentials(app: Application) -> laravel::Result<()> {
    let _ = &app;
    register("node-1", "secret-token").await?;

    app.post("/api/node/heartbeat")
        .json(json!({ "node": "node-1", "token": "wrong-token" }))
        .await
        .assert_unauthorized();

    app.post("/api/node/heartbeat")
        .json(json!({ "node": "missing-node", "token": "secret-token" }))
        .await
        .assert_unauthorized();

    app.post("/api/node/heartbeat")
        .json(json!({
            "node": "node-1",
            "token": "secret-token",
            "hostname": "eu1.example.com",
            "ip_address": "203.0.113.5",
        }))
        .await
        .assert_ok();

    let node = Node::query().filter(Node::name.eq("node-1")).first_or_fail().await?;

    assert_eq!(node.status, "online");
    assert!(node.last_seen_at.is_some());
    assert_eq!(node.hostname.as_deref(), Some("eu1.example.com"));
    assert_eq!(node.ip_address.as_deref(), Some("203.0.113.5"));

    Ok(())
}

#[laravel::test]
async fn an_agent_claims_and_completes_its_next_job(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let node = register("node-2", "token-two").await?;
    let job = queue_job(node.id, "noop.ping").await?;

    app.post("/api/node/jobs/claim")
        .json(json!({ "node": "node-2", "token": "token-two" }))
        .await
        .assert_ok();

    let running = NodeJob::query().filter(NodeJob::id.eq(job.id)).first_or_fail().await?;
    assert_eq!(running.status, "running");
    assert_eq!(running.attempts, 1);

    app.post("/api/node/jobs/claim")
        .json(json!({ "node": "node-2", "token": "token-two" }))
        .await
        .assert_ok();

    let unchanged = NodeJob::query().filter(NodeJob::id.eq(job.id)).first_or_fail().await?;
    assert_eq!(unchanged.attempts, 1);

    app.post("/api/node/jobs/complete")
        .json(json!({
            "node": "node-2",
            "token": "token-two",
            "job_id": job.id,
            "status": "completed",
            "output": "{\"pong\":true}",
        }))
        .await
        .assert_ok();

    let done = NodeJob::query().filter(NodeJob::id.eq(job.id)).first_or_fail().await?;
    assert_eq!(done.status, "completed");
    assert_eq!(done.output.as_deref(), Some("{\"pong\":true}"));
    assert!(done.completed_at.is_some());

    Ok(())
}

#[laravel::test]
async fn nodes_can_only_complete_their_own_jobs_with_a_final_status(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let owner = register("node-owner", "token-owner").await?;
    register("node-other", "token-other").await?;
    let job = queue_job(owner.id, "noop.ping").await?;

    app.post("/api/node/jobs/complete")
        .json(json!({
            "node": "node-other",
            "token": "token-other",
            "job_id": job.id,
            "status": "completed",
        }))
        .await
        .assert_not_found();

    app.post("/api/node/jobs/complete")
        .json(json!({
            "node": "node-owner",
            "token": "token-owner",
            "job_id": job.id,
            "status": "running",
        }))
        .await
        .assert_status(422);

    app.post("/api/node/jobs/complete")
        .json(json!({
            "node": "node-owner",
            "token": "wrong-token",
            "job_id": job.id,
            "status": "completed",
        }))
        .await
        .assert_unauthorized();

    let untouched = NodeJob::query().filter(NodeJob::id.eq(job.id)).first_or_fail().await?;
    assert_eq!(untouched.status, "pending");
    assert!(untouched.completed_at.is_none());

    Ok(())
}
