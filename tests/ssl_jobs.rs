use app::models::{Domain, Node, NodeCredential, NodeJob, SslCertificate, SslDeployment, SslRenewal, Tenant, Website};
use laravel::hash;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use veehost_protocol::{
    ClaimRequest, CompleteJobRequest, EnrollRequest, JobLogEntry, claim_signing_input, complete_signing_input,
    generate_keypair, public_key_from_seed, random_hex, sign_base64, unix_now,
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

struct Agent {
    node: String,
    seed: String,
    public_key: String,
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

async fn enrolled(app: &Application, node_name: &str, token: &str) -> laravel::Result<(Agent, Node)> {
    let node = register(node_name, token).await?;
    let (seed, public_key) = generate_keypair().expect("keypair");

    app.post("/api/node/enroll")
        .json(json!(EnrollRequest {
            node: node_name.to_owned(),
            token: token.to_owned(),
            public_key: public_key.clone(),
            agent_version: AGENT_VERSION.to_owned(),
        }))
        .await
        .assert_ok();

    Ok((
        Agent {
            node: node_name.to_owned(),
            seed,
            public_key,
        },
        node,
    ))
}

fn signed_claim(agent: &Agent) -> Value {
    let timestamp = unix_now();
    let nonce = nonce();
    let message = claim_signing_input(&agent.node, timestamp, &nonce, AGENT_VERSION);
    let signature = sign_base64(&agent.seed, &message).expect("signature");

    json!(ClaimRequest {
        node: agent.node.clone(),
        timestamp,
        nonce,
        agent_version: AGENT_VERSION.to_owned(),
        signature,
    })
}

fn signed_complete(
    agent: &Agent,
    job_id: u64,
    idempotency_key: &str,
    status: &str,
    output: Option<&str>,
    error: Option<&str>,
) -> Value {
    let timestamp = unix_now();
    let nonce = nonce();
    let output = output.map(str::to_owned);
    let error = error.map(str::to_owned);
    let logs = vec![JobLogEntry {
        level: "info".to_owned(),
        message: "job handled".to_owned(),
    }];
    let message = complete_signing_input(
        &agent.node,
        timestamp,
        &nonce,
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
        nonce,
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

async fn seed_job(
    node_id: u64,
    kind: &str,
    payload: &str,
    idempotency_key: &str,
    max_attempts: u32,
) -> laravel::Result<NodeJob> {
    create!(NodeJob {
        node_id,
        kind,
        payload: Some(payload.to_owned()),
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

async fn site(node_id: u64, prefix: &str) -> laravel::Result<(Website, Domain)> {
    let tenant = create!(Tenant {
        parent_id: None,
        name: format!("{prefix} Tenant"),
        slug: format!("{prefix}-tenant"),
        owner_id: None,
        status: "active",
    })
    .await?;

    let website = create!(Website {
        tenant_id: tenant.id,
        node_id: Some(node_id),
        name: format!("{prefix} Site"),
        slug: format!("{prefix}-site"),
        primary_domain: Some(format!("{prefix}.example.com")),
        website_type: "laravel",
        document_root: "public",
        status: "pending",
    })
    .await?;

    let domain = create!(Domain {
        website_id: website.id,
        tenant_id: tenant.id,
        name: format!("{prefix}.example.com"),
        kind: "primary",
        status: "active",
        ssl_enabled: true,
    })
    .await?;

    Ok((website, domain))
}

#[laravel::test]
async fn ssl_issue_job_completion_marks_certificate_and_deployment_completed(app: Application) -> laravel::Result<()> {
    let (agent, node) = enrolled(&app, "ssl-issue-node", "ssl-issue-token").await?;
    let (website, domain) = site(node.id, "ssl-issue").await?;

    let certificate = create!(SslCertificate {
        website_id: website.id,
        domain_id: domain.id,
        common_name: "ssl-issue.example.com",
        provider: "letsencrypt",
        status: "pending",
        auto_renew: true,
        issued_at: None,
        expires_at: None,
    })
    .await?;

    create!(SslDeployment {
        ssl_certificate_id: certificate.id,
        node_id: Some(node.id),
        status: "pending",
        applied_at: None,
        message: Some("Waiting for the agent.".to_owned()),
    })
    .await?;

    let payload = json!({
        "certificate_id": certificate.id,
        "website_id": website.id,
        "domain_id": domain.id,
        "domain": domain.name,
        "provider": "letsencrypt",
    })
    .to_string();
    let job = seed_job(node.id, "ssl.issue", &payload, "ssl-issue-1", 3).await?;

    app.post("/api/node/jobs/claim")
        .json(signed_claim(&agent))
        .await
        .assert_ok();
    let running = NodeJob::query().filter(NodeJob::id.eq(job.id)).first_or_fail().await?;
    assert_eq!(running.status, "running");
    let signature = running.signature.clone().expect("job signature");
    assert!(veehost_protocol::verify_base64(
        &server_public_key(),
        &veehost_protocol::job_signing_input(running.id, "ssl-issue-1", "ssl.issue", &running.payload),
        &signature
    ));

    app.post("/api/node/jobs/complete")
        .json(signed_complete(
            &agent,
            job.id,
            "ssl-issue-1",
            "completed",
            Some("{\"domain\":\"ssl-issue.example.com\"}"),
            None,
        ))
        .await
        .assert_ok();

    let certificate = SslCertificate::query()
        .filter(SslCertificate::id.eq(certificate.id))
        .first_or_fail()
        .await?;
    assert_eq!(certificate.status, "issued");
    assert!(certificate.issued_at.is_some());
    let expires_at = certificate.expires_at.expect("expiry");
    assert!(expires_at > certificate.issued_at.expect("issued_at"));

    let deployment = SslDeployment::query()
        .filter(SslDeployment::ssl_certificate_id.eq(certificate.id))
        .first_or_fail()
        .await?;
    assert_eq!(deployment.status, "completed");
    assert!(deployment.applied_at.is_some());
    assert!(
        deployment
            .message
            .as_deref()
            .unwrap_or_default()
            .contains("ssl-issue.example.com")
    );

    let done = NodeJob::query().filter(NodeJob::id.eq(job.id)).first_or_fail().await?;
    assert_eq!(done.status, "completed");

    Ok(())
}

#[laravel::test]
async fn ssl_issue_job_final_failure_marks_certificate_and_deployment_failed(app: Application) -> laravel::Result<()> {
    let (agent, node) = enrolled(&app, "ssl-fail-node", "ssl-fail-token").await?;
    let (website, domain) = site(node.id, "ssl-fail").await?;

    let certificate = create!(SslCertificate {
        website_id: website.id,
        domain_id: domain.id,
        common_name: "ssl-fail.example.com",
        provider: "letsencrypt",
        status: "pending",
        auto_renew: true,
        issued_at: None,
        expires_at: None,
    })
    .await?;

    create!(SslDeployment {
        ssl_certificate_id: certificate.id,
        node_id: Some(node.id),
        status: "pending",
        applied_at: None,
        message: Some("Waiting for the agent.".to_owned()),
    })
    .await?;

    let payload = json!({ "certificate_id": certificate.id, "domain": "ssl-fail.example.com" }).to_string();
    let job = seed_job(node.id, "ssl.issue", &payload, "ssl-fail-1", 1).await?;

    app.post("/api/node/jobs/claim")
        .json(signed_claim(&agent))
        .await
        .assert_ok();
    app.post("/api/node/jobs/complete")
        .json(signed_complete(
            &agent,
            job.id,
            "ssl-fail-1",
            "failed",
            None,
            Some("acme failed"),
        ))
        .await
        .assert_ok();

    let certificate = SslCertificate::query()
        .filter(SslCertificate::id.eq(certificate.id))
        .first_or_fail()
        .await?;
    assert_eq!(certificate.status, "failed");
    assert!(certificate.issued_at.is_none());

    let deployment = SslDeployment::query()
        .filter(SslDeployment::ssl_certificate_id.eq(certificate.id))
        .first_or_fail()
        .await?;
    assert_eq!(deployment.status, "failed");
    assert!(deployment.applied_at.is_none());
    assert_eq!(deployment.message.as_deref(), Some("acme failed"));

    let done = NodeJob::query().filter(NodeJob::id.eq(job.id)).first_or_fail().await?;
    assert_eq!(done.status, "failed");

    Ok(())
}

#[laravel::test]
async fn ssl_renew_job_completion_marks_certificate_issued_and_renewal_completed(
    app: Application,
) -> laravel::Result<()> {
    let (agent, node) = enrolled(&app, "ssl-renew-node", "ssl-renew-token").await?;
    let (website, domain) = site(node.id, "ssl-renew").await?;

    let certificate = create!(SslCertificate {
        website_id: website.id,
        domain_id: domain.id,
        common_name: "ssl-renew.example.com",
        provider: "letsencrypt",
        status: "pending",
        auto_renew: true,
        issued_at: None,
        expires_at: None,
    })
    .await?;

    create!(SslRenewal {
        ssl_certificate_id: certificate.id,
        status: "pending",
        attempted_at: None,
        message: None,
    })
    .await?;

    let payload = json!({ "certificate_id": certificate.id, "domain": "ssl-renew.example.com" }).to_string();
    let job = seed_job(node.id, "ssl.renew", &payload, "ssl-renew-1", 3).await?;

    app.post("/api/node/jobs/claim")
        .json(signed_claim(&agent))
        .await
        .assert_ok();
    app.post("/api/node/jobs/complete")
        .json(signed_complete(
            &agent,
            job.id,
            "ssl-renew-1",
            "completed",
            Some("{\"domain\":\"ssl-renew.example.com\"}"),
            None,
        ))
        .await
        .assert_ok();

    let certificate = SslCertificate::query()
        .filter(SslCertificate::id.eq(certificate.id))
        .first_or_fail()
        .await?;
    assert_eq!(certificate.status, "issued");
    assert!(certificate.issued_at.is_some());
    assert!(certificate.expires_at.is_some());

    let renewal = SslRenewal::query()
        .filter(SslRenewal::ssl_certificate_id.eq(certificate.id))
        .first_or_fail()
        .await?;
    assert_eq!(renewal.status, "completed");
    assert!(renewal.attempted_at.is_some());
    assert!(
        renewal
            .message
            .as_deref()
            .unwrap_or_default()
            .contains("ssl-renew.example.com")
    );

    Ok(())
}

#[laravel::test]
async fn ssl_renew_job_retries_then_marks_renewal_and_certificate_failed(app: Application) -> laravel::Result<()> {
    let (agent, node) = enrolled(&app, "ssl-renew-fail-node", "ssl-renew-fail-token").await?;
    let (website, domain) = site(node.id, "ssl-renew-fail").await?;

    let certificate = create!(SslCertificate {
        website_id: website.id,
        domain_id: domain.id,
        common_name: "ssl-renew-fail.example.com",
        provider: "letsencrypt",
        status: "pending",
        auto_renew: true,
        issued_at: None,
        expires_at: None,
    })
    .await?;

    create!(SslRenewal {
        ssl_certificate_id: certificate.id,
        status: "pending",
        attempted_at: None,
        message: None,
    })
    .await?;

    let payload = json!({ "certificate_id": certificate.id, "domain": "ssl-renew-fail.example.com" }).to_string();
    let job = seed_job(node.id, "ssl.renew", &payload, "ssl-renew-fail-1", 2).await?;

    app.post("/api/node/jobs/claim")
        .json(signed_claim(&agent))
        .await
        .assert_ok();
    app.post("/api/node/jobs/complete")
        .json(signed_complete(
            &agent,
            job.id,
            "ssl-renew-fail-1",
            "failed",
            None,
            Some("first error"),
        ))
        .await
        .assert_ok();

    let retried = NodeJob::query().filter(NodeJob::id.eq(job.id)).first_or_fail().await?;
    assert_eq!(retried.status, "pending");
    assert_eq!(retried.attempts, 1);

    let renewal = SslRenewal::query()
        .filter(SslRenewal::ssl_certificate_id.eq(certificate.id))
        .first_or_fail()
        .await?;
    assert_eq!(renewal.status, "pending");
    assert!(renewal.attempted_at.is_some());
    assert_eq!(renewal.message.as_deref(), Some("first error"));

    let certificate_after_retry = SslCertificate::query()
        .filter(SslCertificate::id.eq(certificate.id))
        .first_or_fail()
        .await?;
    assert_eq!(certificate_after_retry.status, "pending");

    app.post("/api/node/jobs/claim")
        .json(signed_claim(&agent))
        .await
        .assert_ok();
    app.post("/api/node/jobs/complete")
        .json(signed_complete(
            &agent,
            job.id,
            "ssl-renew-fail-1",
            "failed",
            None,
            Some("second error"),
        ))
        .await
        .assert_ok();

    let failed = NodeJob::query().filter(NodeJob::id.eq(job.id)).first_or_fail().await?;
    assert_eq!(failed.status, "failed");

    let certificate = SslCertificate::query()
        .filter(SslCertificate::id.eq(certificate.id))
        .first_or_fail()
        .await?;
    assert_eq!(certificate.status, "failed");

    let renewal = SslRenewal::query()
        .filter(SslRenewal::ssl_certificate_id.eq(certificate.id))
        .first_or_fail()
        .await?;
    assert_eq!(renewal.status, "failed");
    assert_eq!(renewal.message.as_deref(), Some("second error"));

    assert!(!agent.public_key.is_empty());

    Ok(())
}
