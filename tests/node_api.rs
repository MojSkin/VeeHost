use app::models::{CronJob, Node, NodeCredential, NodeHeartbeat, NodeJob, NodeJobLog, Tenant, Website};
use laravel::hash;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use veehost_protocol::{
    ClaimRequest, CompleteJobRequest, EnrollRequest, HeartbeatRequest, JobLogEntry, claim_signing_input,
    complete_signing_input, generate_keypair, heartbeat_signing_input, job_signing_input, public_key_from_seed,
    random_hex, sign_base64, unix_now, verify_base64,
};

const AGENT_VERSION: &str = "1.0.0";

// Must match the AGENT_SIGNING_KEY override in src/testing.rs.
const TEST_SERVER_SEED: &str = "AQIDBAUGBwgJCgsMDQ4PEBESExQVFhcYGRobHB0eHyA=";

fn server_seed() -> String {
    TEST_SERVER_SEED.to_owned()
}

fn server_public_key() -> String {
    public_key_from_seed(&server_seed()).expect("valid AGENT_SIGNING_KEY")
}

fn nonce() -> String {
    random_hex(16)
}

async fn register(name: &str, token: &str) -> laravel::Result<Node> {
    let node = create!(Node {
        name,
        hostname: None,
        ip_address: None,
        status: "pending",
        last_seen_at: None,
    })
    .await?;

    let token_hash = hash::make(token).await?;

    create!(NodeCredential {
        node_id: node.id,
        kind: "bootstrap_token",
        name: Some("Bootstrap token".to_owned()),
        secret_hash: Some(token_hash.as_str().to_owned()),
        public_key: None,
        fingerprint: None,
        status: "active",
        expires_at: None,
        revoked_at: None,
        last_used_at: None,
    })
    .await?;

    Ok(node)
}

struct Agent {
    node: String,
    seed: String,
    public_key: String,
}

fn new_keypair() -> (String, String) {
    generate_keypair().expect("keypair")
}

fn enroll_body(node: &str, token: &str, public_key: &str) -> Value {
    json!(EnrollRequest {
        node: node.to_owned(),
        token: token.to_owned(),
        public_key: public_key.to_owned(),
        agent_version: AGENT_VERSION.to_owned(),
    })
}

fn signed_heartbeat(agent: &Agent, timestamp: i64, nonce: &str) -> Value {
    let hostname = Some("eu1.example.com".to_owned());
    let ip_address = Some("203.0.113.5".to_owned());
    let message = heartbeat_signing_input(&agent.node, timestamp, nonce, AGENT_VERSION, &hostname, &ip_address);
    let signature = sign_base64(&agent.seed, &message).expect("signature");

    json!(HeartbeatRequest {
        node: agent.node.clone(),
        timestamp,
        nonce: nonce.to_owned(),
        agent_version: AGENT_VERSION.to_owned(),
        signature,
        hostname,
        ip_address,
        metrics: None,
    })
}

fn signed_claim(agent: &Agent, timestamp: i64, nonce: &str) -> Value {
    let message = claim_signing_input(&agent.node, timestamp, nonce, AGENT_VERSION);
    let signature = sign_base64(&agent.seed, &message).expect("signature");

    json!(ClaimRequest {
        node: agent.node.clone(),
        timestamp,
        nonce: nonce.to_owned(),
        agent_version: AGENT_VERSION.to_owned(),
        signature,
    })
}

#[allow(clippy::too_many_arguments)]
fn signed_complete(
    agent: &Agent,
    timestamp: i64,
    nonce: &str,
    job_id: u64,
    idempotency_key: &str,
    status: &str,
    output: Option<&str>,
    error: Option<&str>,
) -> Value {
    let output = output.map(str::to_owned);
    let error = error.map(str::to_owned);
    let logs = vec![JobLogEntry {
        level: "info".to_owned(),
        message: "job handled".to_owned(),
    }];
    let message = complete_signing_input(
        &agent.node,
        timestamp,
        nonce,
        AGENT_VERSION,
        job_id,
        idempotency_key,
        status,
        &output,
        &error,
        &logs,
    );
    let signature = sign_base64(&agent.seed, &message).expect("signature");

    json!(CompleteJobRequest {
        node: agent.node.clone(),
        timestamp,
        nonce: nonce.to_owned(),
        agent_version: AGENT_VERSION.to_owned(),
        signature,
        job_id,
        idempotency_key: idempotency_key.to_owned(),
        status: status.to_owned(),
        output,
        error,
        logs,
    })
}

async fn seed_job(node_id: u64, kind: &str, idempotency_key: &str, max_attempts: u32) -> laravel::Result<NodeJob> {
    create!(NodeJob {
        node_id,
        kind,
        payload: Some("{}".to_owned()),
        output: None,
        error: None,
        idempotency_key: Some(idempotency_key.to_owned()),
        signature: None,
        status: "pending",
        max_attempts,
        available_at: None,
        completed_at: None,
        ..
    })
    .await
}

async fn enrolled(app: &Application, node_name: &str, token: &str) -> laravel::Result<Agent> {
    register(node_name, token).await?;
    let (seed, public_key) = new_keypair();

    app.post("/api/node/enroll")
        .json(enroll_body(node_name, token, &public_key))
        .await
        .assert_ok();

    Ok(Agent {
        node: node_name.to_owned(),
        seed,
        public_key,
    })
}

#[laravel::test]
async fn enrollment_checks_the_bootstrap_token_public_key_and_version(app: Application) -> laravel::Result<()> {
    let _ = &app;
    register("node-1", "bootstrap-one").await?;
    let (seed, public_key) = new_keypair();
    let _ = seed;

    app.post("/api/node/enroll")
        .json(enroll_body("node-1", "wrong-token", &public_key))
        .await
        .assert_unauthorized();

    app.post("/api/node/enroll")
        .json(enroll_body("node-1", "bootstrap-one", "not-a-public-key"))
        .await
        .assert_status(422);

    app.post("/api/node/enroll")
        .json(json!({
            "node": "node-1",
            "token": "bootstrap-one",
            "public_key": public_key,
            "agent_version": "2.0.0",
        }))
        .await
        .assert_status(426);

    app.post("/api/node/enroll")
        .json(enroll_body("node-1", "bootstrap-one", &public_key))
        .await
        .assert_ok();

    let node = Node::query().filter(Node::name.eq("node-1")).first_or_fail().await?;
    let credentials = NodeCredential::query()
        .filter(NodeCredential::node_id.eq(node.id))
        .get()
        .await?;
    let signing = credentials
        .iter()
        .filter(|credential| credential.kind == "signing_key" && credential.status == "active")
        .count();
    let bootstrap_active = credentials
        .iter()
        .filter(|credential| credential.kind == "bootstrap_token" && credential.status == "active")
        .count();

    assert_eq!(signing, 1);
    assert_eq!(bootstrap_active, 0);

    // The bootstrap token cannot be used twice.
    app.post("/api/node/enroll")
        .json(enroll_body("node-1", "bootstrap-one", &public_key))
        .await
        .assert_unauthorized();

    // An already enrolled node needs a token rotation before a new key can enroll.
    let rotated_hash = hash::make("bootstrap-two").await?;
    create!(NodeCredential {
        node_id: node.id,
        kind: "bootstrap_token",
        name: Some("Bootstrap token".to_owned()),
        secret_hash: Some(rotated_hash.as_str().to_owned()),
        public_key: None,
        fingerprint: None,
        status: "active",
        expires_at: None,
        revoked_at: None,
        last_used_at: None,
    })
    .await?;

    app.post("/api/node/enroll")
        .json(enroll_body("node-1", "bootstrap-two", &public_key))
        .await
        .assert_status(409);

    Ok(())
}

#[laravel::test]
async fn signed_heartbeats_update_the_node_and_are_recorded(app: Application) -> laravel::Result<()> {
    let agent = enrolled(&app, "node-hb", "token-hb").await?;

    app.post("/api/node/heartbeat")
        .json(signed_heartbeat(&agent, unix_now(), &nonce()))
        .await
        .assert_ok();

    let node = Node::query().filter(Node::name.eq("node-hb")).first_or_fail().await?;
    assert_eq!(node.status, "online");
    assert!(node.last_seen_at.is_some());
    assert_eq!(node.hostname.as_deref(), Some("eu1.example.com"));
    assert_eq!(node.ip_address.as_deref(), Some("203.0.113.5"));

    let heartbeats = NodeHeartbeat::query()
        .filter(NodeHeartbeat::node_id.eq(node.id))
        .get()
        .await?;
    assert_eq!(heartbeats.len(), 1);
    assert_eq!(heartbeats[0].agent_version, AGENT_VERSION);
    assert_eq!(heartbeats[0].protocol_version, 1);

    // A tampered signature is rejected.
    let mut tampered = signed_heartbeat(&agent, unix_now(), &nonce());
    tampered["signature"] = json!(sign_base64(&new_keypair().0, "other message").expect("signature"));
    app.post("/api/node/heartbeat")
        .json(tampered)
        .await
        .assert_unauthorized();

    // A stale timestamp is rejected.
    app.post("/api/node/heartbeat")
        .json(signed_heartbeat(&agent, unix_now() - 3600, &nonce()))
        .await
        .assert_unauthorized();

    // A nonce cannot be reused.
    let reused = nonce();
    app.post("/api/node/heartbeat")
        .json(signed_heartbeat(&agent, unix_now(), &reused))
        .await
        .assert_ok();
    app.post("/api/node/heartbeat")
        .json(signed_heartbeat(&agent, unix_now(), &reused))
        .await
        .assert_unauthorized();

    // An unsupported agent protocol version is rejected.
    let message = heartbeat_signing_input(
        &agent.node,
        unix_now(),
        &nonce(),
        "2.0.0",
        &Some("eu1.example.com".to_owned()),
        &Some("203.0.113.5".to_owned()),
    );
    let signature = sign_base64(&agent.seed, &message).expect("signature");
    app.post("/api/node/heartbeat")
        .json(json!({
            "node": agent.node,
            "timestamp": unix_now(),
            "nonce": nonce(),
            "agent_version": "2.0.0",
            "signature": signature,
            "hostname": "eu1.example.com",
            "ip_address": "203.0.113.5",
        }))
        .await
        .assert_status(426);

    Ok(())
}

#[laravel::test]
async fn agents_claim_signed_jobs_and_report_results_idempotently(app: Application) -> laravel::Result<()> {
    let agent = enrolled(&app, "node-job", "token-job").await?;
    let node = Node::query().filter(Node::name.eq("node-job")).first_or_fail().await?;

    // Unsupported job kinds are never handed to the agent.
    let forbidden = seed_job(node.id, "shell.exec", "forbidden-1", 3).await?;
    app.post("/api/node/jobs/claim")
        .json(signed_claim(&agent, unix_now(), &nonce()))
        .await
        .assert_ok();
    let forbidden_after = NodeJob::query()
        .filter(NodeJob::id.eq(forbidden.id))
        .first_or_fail()
        .await?;
    assert_eq!(forbidden_after.status, "pending");

    let job = seed_job(node.id, "noop.ping", "job-key-1", 3).await?;

    app.post("/api/node/jobs/claim")
        .json(signed_claim(&agent, unix_now(), &nonce()))
        .await
        .assert_ok();

    let running = NodeJob::query().filter(NodeJob::id.eq(job.id)).first_or_fail().await?;
    assert_eq!(running.status, "running");
    assert_eq!(running.attempts, 1);
    let signature = running.signature.clone().expect("job signature");
    let signed_message = job_signing_input(running.id, "job-key-1", "noop.ping", &running.payload);
    assert!(verify_base64(&server_public_key(), &signed_message, &signature));

    // A running job is not claimed a second time.
    app.post("/api/node/jobs/claim")
        .json(signed_claim(&agent, unix_now(), &nonce()))
        .await
        .assert_ok();
    let still_running = NodeJob::query().filter(NodeJob::id.eq(job.id)).first_or_fail().await?;
    assert_eq!(still_running.attempts, 1);

    // A different idempotency key is rejected.
    app.post("/api/node/jobs/complete")
        .json(signed_complete(
            &agent,
            unix_now(),
            &nonce(),
            job.id,
            "another-key",
            "completed",
            Some("{\"pong\":true}"),
            None,
        ))
        .await
        .assert_status(409);

    app.post("/api/node/jobs/complete")
        .json(signed_complete(
            &agent,
            unix_now(),
            &nonce(),
            job.id,
            "job-key-1",
            "completed",
            Some("{\"pong\":true}"),
            None,
        ))
        .await
        .assert_ok();

    let done = NodeJob::query().filter(NodeJob::id.eq(job.id)).first_or_fail().await?;
    assert_eq!(done.status, "completed");
    assert_eq!(done.output.as_deref(), Some("{\"pong\":true}"));
    assert!(done.completed_at.is_some());

    let logs_before = NodeJobLog::query()
        .filter(NodeJobLog::node_job_id.eq(job.id))
        .count()
        .await?;
    assert!(logs_before >= 2);

    // Repeating the same report is accepted and changes nothing.
    app.post("/api/node/jobs/complete")
        .json(signed_complete(
            &agent,
            unix_now(),
            &nonce(),
            job.id,
            "job-key-1",
            "completed",
            Some("{\"pong\":true}"),
            None,
        ))
        .await
        .assert_ok();
    let logs_after = NodeJobLog::query()
        .filter(NodeJobLog::node_job_id.eq(job.id))
        .count()
        .await?;
    assert_eq!(logs_before, logs_after);

    Ok(())
}

#[laravel::test]
async fn failed_jobs_retry_until_max_attempts_and_then_fail(app: Application) -> laravel::Result<()> {
    let agent = enrolled(&app, "node-retry", "token-retry").await?;
    let node = Node::query()
        .filter(Node::name.eq("node-retry"))
        .first_or_fail()
        .await?;
    let job = seed_job(node.id, "noop.ping", "retry-key-1", 2).await?;

    app.post("/api/node/jobs/claim")
        .json(signed_claim(&agent, unix_now(), &nonce()))
        .await
        .assert_ok();
    app.post("/api/node/jobs/complete")
        .json(signed_complete(
            &agent,
            unix_now(),
            &nonce(),
            job.id,
            "retry-key-1",
            "failed",
            None,
            Some("boom"),
        ))
        .await
        .assert_ok();

    let retried = NodeJob::query().filter(NodeJob::id.eq(job.id)).first_or_fail().await?;
    assert_eq!(retried.status, "pending");
    assert_eq!(retried.attempts, 1);
    assert_eq!(retried.error.as_deref(), Some("boom"));
    assert!(retried.completed_at.is_none());

    app.post("/api/node/jobs/claim")
        .json(signed_claim(&agent, unix_now(), &nonce()))
        .await
        .assert_ok();
    app.post("/api/node/jobs/complete")
        .json(signed_complete(
            &agent,
            unix_now(),
            &nonce(),
            job.id,
            "retry-key-1",
            "failed",
            None,
            Some("boom again"),
        ))
        .await
        .assert_ok();

    let failed = NodeJob::query().filter(NodeJob::id.eq(job.id)).first_or_fail().await?;
    assert_eq!(failed.status, "failed");
    assert_eq!(failed.attempts, 2);
    assert!(failed.completed_at.is_some());

    Ok(())
}

#[laravel::test]
async fn revoked_signing_keys_are_rejected(app: Application) -> laravel::Result<()> {
    let agent = enrolled(&app, "node-revoked", "token-revoked").await?;
    let node = Node::query()
        .filter(Node::name.eq("node-revoked"))
        .first_or_fail()
        .await?;

    app.post("/api/node/heartbeat")
        .json(signed_heartbeat(&agent, unix_now(), &nonce()))
        .await
        .assert_ok();

    let credentials = NodeCredential::query()
        .filter(
            NodeCredential::node_id.eq(node.id)
                & NodeCredential::kind.eq("signing_key")
                & NodeCredential::status.eq("active"),
        )
        .get()
        .await?;

    for mut credential in credentials {
        update!(credential {
            status: "revoked",
            revoked_at: Some(laravel::now()),
        })
        .await?;
    }

    app.post("/api/node/heartbeat")
        .json(signed_heartbeat(&agent, unix_now(), &nonce()))
        .await
        .assert_unauthorized();

    assert!(agent.public_key.len() > 20);

    Ok(())
}

#[laravel::test]
async fn completed_cron_run_jobs_update_cron_job_execution_fields(app: Application) -> laravel::Result<()> {
    let agent = enrolled(&app, "node-cron", "token-cron").await?;
    let node = Node::query().filter(Node::name.eq("node-cron")).first_or_fail().await?;
    let suffix = random_hex(8);
    let tenant = create!(Tenant {
        parent_id: None,
        name: format!("Cron API Tenant {suffix}"),
        slug: format!("cron-api-tenant-{suffix}"),
        owner_id: None,
        status: "active",
    })
    .await?;
    let website = create!(Website {
        tenant_id: tenant.id,
        owner_id: None,
        node_id: Some(node.id),
        name: format!("Cron API Site {suffix}"),
        slug: format!("cron-api-site-{suffix}"),
        primary_domain: None,
        website_type: "laravel",
        document_root: "public",
        status: "active",
    })
    .await?;
    let cron_job = create!(CronJob {
        website_id: website.id,
        schedule: "* * * * *",
        command: "echo ok",
        enabled: true,
        last_run_at: None,
        last_status: None,
    })
    .await?;

    let payload = json!({
        "website_id": website.id,
        "cron_job_id": cron_job.id,
        "slug": website.slug,
        "user": "www-data",
        "command": "echo ok"
    })
    .to_string();
    let job = create!(NodeJob {
        node_id: node.id,
        kind: "cron.run",
        payload: Some(payload),
        output: None,
        error: None,
        idempotency_key: Some(format!("cron-run-{suffix}")),
        signature: None,
        status: "pending",
        max_attempts: 1,
        available_at: None,
        completed_at: None,
        ..
    })
    .await?;

    app.post("/api/node/jobs/claim")
        .json(signed_claim(&agent, unix_now(), &nonce()))
        .await
        .assert_ok();
    app.post("/api/node/jobs/complete")
        .json(signed_complete(
            &agent,
            unix_now(),
            &nonce(),
            job.id,
            &format!("cron-run-{suffix}"),
            "completed",
            Some("{\"detail\":\"ok\"}"),
            None,
        ))
        .await
        .assert_ok();

    let completed = CronJob::query()
        .filter(CronJob::id.eq(cron_job.id))
        .first_or_fail()
        .await?;
    assert!(completed.last_run_at.is_some());
    assert_eq!(completed.last_status.as_deref(), Some("completed"));

    Ok(())
}
