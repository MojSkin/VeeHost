use std::net::IpAddr;

use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use laravel::validation::invalid;
use laravel::{cache, hash};
use serde::de::DeserializeOwned;
use serde_json::json;
use veehost_protocol::{
    CLOCK_SKEW_SECONDS, ClaimRequest, ClaimResponse, CompleteJobRequest, CompleteJobResponse, DEFAULT_MAX_ATTEMPTS,
    EnrollRequest, EnrollResponse, HEARTBEAT_INTERVAL_SECONDS, HeartbeatRequest, HeartbeatResponse, JOB_KINDS,
    JobDescriptor, PROTOCOL_VERSION, claim_signing_input, complete_signing_input, heartbeat_signing_input,
    is_supported_job_kind, job_signing_input, public_key_from_seed, sha256_hex, unix_now, valid_public_key,
    verify_base64,
};

use laravel::config::Section;

use crate::config::services::Agent;
use crate::models::{Node, NodeCredential, NodeHeartbeat, NodeJob, NodeJobLog};
use crate::support::audit;

const MAX_OUTPUT_BYTES: usize = 64 * 1024;
const MAX_LOG_ENTRIES: usize = 50;
const MAX_LOG_BYTES: usize = 2 * 1024;

fn parse_body<T: DeserializeOwned>(request: &Request) -> laravel::Result<T> {
    let raw = request
        .content()
        .ok_or_else(|| laravel::abort_with(400, "A JSON body is required."))?;

    serde_json::from_slice(raw).map_err(|_| laravel::abort_with(422, "The JSON body is not valid."))
}

fn signing_seed(agent: &Agent) -> laravel::Result<String> {
    agent
        .signing_key
        .clone()
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| laravel::abort_with(500, "AGENT_SIGNING_KEY is not configured."))
}

fn validate_agent_version(agent_version: &str) -> laravel::Result<()> {
    if agent_version.is_empty() || agent_version.len() > 32 {
        return Err(laravel::abort_with(422, "The agent version is not valid."));
    }

    let major = agent_version
        .split(['.', '-'])
        .next()
        .and_then(|part| part.parse::<u32>().ok());

    if major != Some(PROTOCOL_VERSION) {
        return Err(laravel::abort_with(
            426,
            "Unsupported agent version. Protocol version 1 is required.",
        ));
    }

    Ok(())
}

fn validate_nonce(nonce: &str) -> laravel::Result<()> {
    let valid = (16..=64).contains(&nonce.len())
        && nonce
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-' || character == '_');

    if !valid {
        return Err(laravel::abort_with(422, "The request nonce is not valid."));
    }

    Ok(())
}

async fn active_credentials(node_id: u64, kind: &str) -> laravel::Result<Vec<NodeCredential>> {
    NodeCredential::query()
        .filter(
            NodeCredential::node_id.eq(node_id) & NodeCredential::kind.eq(kind) & NodeCredential::status.eq("active"),
        )
        .order_by(NodeCredential::id.desc())
        .get()
        .await
}

/// Check the signed request envelope: agent version, clock window, node, active signing key,
/// Ed25519 signature over the canonical message, and single use of the nonce.
#[allow(clippy::too_many_arguments)]
async fn verify_signed(
    agent: &Agent,
    node_name: &str,
    timestamp: i64,
    nonce: &str,
    agent_version: &str,
    message: &str,
    signature: &str,
    client_cert_fingerprint: Option<&str>,
) -> laravel::Result<(Node, NodeCredential)> {
    validate_agent_version(agent_version)?;
    validate_nonce(nonce)?;

    if (unix_now() - timestamp).abs() > CLOCK_SKEW_SECONDS {
        return Err(laravel::abort_with(
            401,
            "The request timestamp is outside the allowed window.",
        ));
    }

    let node = Node::query()
        .filter(Node::name.eq(node_name))
        .first()
        .await?
        .ok_or_else(|| laravel::abort_with(401, "Unknown node or invalid signature."))?;

    let Some(mut credential) = active_credentials(node.id, "signing_key").await?.into_iter().next() else {
        return Err(laravel::abort_with(
            401,
            "This node has no active signing key. Enroll the agent first.",
        ));
    };

    let public_key = credential.public_key.as_deref().unwrap_or_default();

    if !verify_base64(public_key, message, signature) {
        return Err(laravel::abort_with(401, "Invalid request signature."));
    }

    if agent.mtls_required {
        let expected = credential.fingerprint.clone().unwrap_or_default();
        let provided = client_cert_fingerprint.unwrap_or_default();
        if provided.is_empty() || expected.is_empty() || provided != expected {
            return Err(laravel::abort_with(401, "A valid client certificate is required."));
        }
    }

    let nonce_key = format!("node:nonce:{}:{}", node.id, nonce);
    let fresh = cache::add(nonce_key.as_str(), true, 10.minutes()).await?;

    if !fresh {
        return Err(laravel::abort_with(401, "This request nonce was already used."));
    }

    update!(credential {
        last_used_at: laravel::now(),
    })
    .await?;

    Ok((node, credential))
}

async fn revoke_credentials(credentials: Vec<NodeCredential>) -> laravel::Result<()> {
    for mut credential in credentials {
        update!(credential {
            status: "revoked",
            revoked_at: Some(laravel::now()),
        })
        .await?;
    }

    Ok(())
}

/// Exchange a one-time bootstrap token for a node signing key.
pub async fn enroll(agent: Section<Agent>, request: Request) -> laravel::Result<Json<serde_json::Value>> {
    let payload: EnrollRequest = parse_body(&request)?;

    if payload.node.trim().is_empty() || payload.node.len() > 100 {
        invalid!(node => "The node name is not valid.");
    }

    if !valid_public_key(&payload.public_key) {
        invalid!(public_key => "The public key must be an Ed25519 key in base64.");
    }

    validate_agent_version(&payload.agent_version)?;

    let node = Node::query()
        .filter(Node::name.eq(payload.node.trim()))
        .first()
        .await?
        .ok_or_else(|| laravel::abort_with(401, "Unknown node or invalid bootstrap token."))?;

    let bootstrap = active_credentials(node.id, "bootstrap_token").await?;
    let mut accepted = false;
    for credential in &bootstrap {
        if let Some(stored) = credential.secret_hash.as_deref()
            && hash::check(&payload.token, stored).await
        {
            accepted = true;
            break;
        }
    }

    if !accepted {
        return Err(laravel::abort_with(401, "Unknown node or invalid bootstrap token."));
    }

    if !active_credentials(node.id, "signing_key").await?.is_empty() {
        return Err(laravel::abort_with(
            409,
            "This node already has an enrolled agent. Rotate the node token to enroll a new agent.",
        ));
    }

    revoke_credentials(bootstrap).await?;

    let public_key = payload.public_key.trim().to_owned();
    create!(NodeCredential {
        node_id: node.id,
        kind: "signing_key",
        name: Some("Agent signing key".to_owned()),
        secret_hash: None,
        public_key: Some(public_key.clone()),
        fingerprint: Some(sha256_hex(&public_key)),
        status: "active",
        expires_at: None,
        revoked_at: None,
        last_used_at: None,
    })
    .await?;

    audit::record(
        None,
        "nodes.agent_enrolled",
        &format!(
            "Agent enrolled for node '{}' with signing key {}",
            node.name,
            &sha256_hex(&public_key)[..12]
        ),
    )
    .await?;

    let server_public_key = public_key_from_seed(&signing_seed(&agent)?)
        .map_err(|_| laravel::abort_with(500, "AGENT_SIGNING_KEY is not valid."))?;

    Ok(Json(json!(EnrollResponse {
        protocol_version: PROTOCOL_VERSION,
        signing_public_key: server_public_key,
        heartbeat_interval_seconds: HEARTBEAT_INTERVAL_SECONDS,
    })))
}

pub async fn heartbeat(agent: Section<Agent>, request: Request) -> laravel::Result<Json<serde_json::Value>> {
    let payload: HeartbeatRequest = parse_body(&request)?;

    let hostname = payload
        .hostname
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    let ip_address = payload
        .ip_address
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);

    if hostname.as_deref().is_some_and(|value| value.len() > 255) {
        invalid!(hostname => "The hostname may not be longer than 255 characters.");
    }

    if let Some(ip) = ip_address.as_deref()
        && ip.parse::<IpAddr>().is_err()
    {
        invalid!(ip_address => "The IP address is not valid.");
    }

    let message = heartbeat_signing_input(
        &payload.node,
        payload.timestamp,
        &payload.nonce,
        &payload.agent_version,
        &hostname,
        &ip_address,
    );

    let client_cert = request
        .headers()
        .get("x-client-cert-fingerprint")
        .and_then(|value| value.to_str().ok());

    let (mut node, _) = verify_signed(
        &agent,
        &payload.node,
        payload.timestamp,
        &payload.nonce,
        &payload.agent_version,
        &message,
        &payload.signature,
        client_cert,
    )
    .await?;

    let next_hostname = hostname.or_else(|| node.hostname.clone());
    let next_ip = ip_address.or_else(|| node.ip_address.clone());

    update!(node {
        status: "online",
        last_seen_at: laravel::now(),
        hostname: next_hostname,
        ip_address: next_ip,
    })
    .await?;

    create!(NodeHeartbeat {
        node_id: node.id,
        agent_version: payload.agent_version.clone(),
        protocol_version: PROTOCOL_VERSION as i32,
        status: "online",
        metadata: Some(
            json!({
                "hostname": node.hostname,
                "ip_address": node.ip_address,
            })
            .to_string(),
        ),
        received_at: laravel::now(),
    })
    .await?;

    if let Some(metrics) = payload.metrics {
        crate::support::monitoring::record_node_metrics(node.id, &metrics).await?;
    }

    Ok(Json(json!(HeartbeatResponse {
        status: "online".to_owned(),
        protocol_version: PROTOCOL_VERSION,
    })))
}

pub async fn claim_job(agent: Section<Agent>, request: Request) -> laravel::Result<Json<serde_json::Value>> {
    let payload: ClaimRequest = parse_body(&request)?;

    let message = claim_signing_input(&payload.node, payload.timestamp, &payload.nonce, &payload.agent_version);

    let client_cert = request
        .headers()
        .get("x-client-cert-fingerprint")
        .and_then(|value| value.to_str().ok());

    let (node, _) = verify_signed(
        &agent,
        &payload.node,
        payload.timestamp,
        &payload.nonce,
        &payload.agent_version,
        &message,
        &payload.signature,
        client_cert,
    )
    .await?;

    let seed = signing_seed(&agent)?;
    let now: Timestamp = laravel::now().into();

    // Return stale running jobs to the queue when their lease has expired.
    let running = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id) & NodeJob::status.eq("running"))
        .order_by(NodeJob::id.asc())
        .get()
        .await?;
    for mut stale in running {
        if let Some(lease_expires_at) = stale.available_at
            && lease_expires_at <= now
        {
            create!(NodeJobLog {
                node_job_id: stale.id,
                level: "warn",
                message: "Job lease expired; returning the job to the queue.",
                created_at: Some(laravel::now()),
            })
            .await?;
            update!(stale {
                status: "pending",
                available_at: None::<Timestamp>,
                signature: None::<String>,
            })
            .await?;
        }
    }

    let pending = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id) & NodeJob::status.eq("pending"))
        .order_by(NodeJob::id.asc())
        .get()
        .await?;

    let mut descriptor = None;

    for mut job in pending {
        if !is_supported_job_kind(&job.kind) || !JOB_KINDS.contains(&job.kind.as_str()) {
            continue;
        }

        // Scheduled jobs become claimable only when their run time is due.
        if !crate::support::scheduler::job_ready(&job.status, job.available_at, now) {
            continue;
        }

        let max_attempts = if job.max_attempts == 0 {
            DEFAULT_MAX_ATTEMPTS
        } else {
            job.max_attempts
        };

        if job.attempts >= max_attempts {
            update!(job {
                status: "failed",
                error: Some("Maximum attempts reached.".to_owned()),
                completed_at: Some(laravel::now()),
            })
            .await?;
            continue;
        }

        let attempts = job.attempts + 1;
        let idempotency_key = job
            .idempotency_key
            .clone()
            .unwrap_or_else(|| format!("job-{}-{}", job.id, attempts));
        let signature = veehost_protocol::sign_base64(
            &seed,
            &job_signing_input(job.id, &idempotency_key, &job.kind, &job.payload),
        )
        .map_err(|_| laravel::abort_with(500, "AGENT_SIGNING_KEY is not valid."))?;

        let id = job.id;
        let kind = job.kind.clone();
        let payload_value = job.payload.clone();

        update!(job {
            status: "running",
            attempts,
            idempotency_key: Some(idempotency_key.clone()),
            signature: Some(signature.clone()),
            available_at: Some(now + ToSpan::minutes(15)),
        })
        .await?;

        descriptor = Some(JobDescriptor {
            id,
            kind,
            payload: payload_value,
            idempotency_key,
            attempts,
            max_attempts,
            signature,
        });
        break;
    }

    Ok(Json(json!(ClaimResponse {
        protocol_version: PROTOCOL_VERSION,
        job: descriptor,
    })))
}

pub async fn complete_job(agent: Section<Agent>, request: Request) -> laravel::Result<Json<serde_json::Value>> {
    let payload: CompleteJobRequest = parse_body(&request)?;

    if !matches!(payload.status.as_str(), "completed" | "failed") {
        invalid!(status => "The status must be completed or failed.");
    }

    if payload.idempotency_key.is_empty() || payload.idempotency_key.len() > 64 {
        invalid!(idempotency_key => "The idempotency key is not valid.");
    }

    if payload
        .output
        .as_deref()
        .is_some_and(|value| value.len() > MAX_OUTPUT_BYTES)
    {
        invalid!(output => "The output is too large.");
    }

    if payload
        .error
        .as_deref()
        .is_some_and(|value| value.len() > MAX_OUTPUT_BYTES)
    {
        invalid!(error => "The error is too large.");
    }

    if payload.logs.len() > MAX_LOG_ENTRIES {
        invalid!(logs => "Too many log entries.");
    }

    for entry in &payload.logs {
        if !matches!(entry.level.as_str(), "info" | "warn" | "error") {
            invalid!(logs => "A log level must be info, warn or error.");
        }

        if entry.message.len() > MAX_LOG_BYTES {
            invalid!(logs => "A log message is too large.");
        }
    }

    let message = complete_signing_input(
        &payload.node,
        payload.timestamp,
        &payload.nonce,
        &payload.agent_version,
        payload.job_id,
        &payload.idempotency_key,
        &payload.status,
        &payload.output,
        &payload.error,
        &payload.logs,
    );

    let client_cert = request
        .headers()
        .get("x-client-cert-fingerprint")
        .and_then(|value| value.to_str().ok());

    let (node, _) = verify_signed(
        &agent,
        &payload.node,
        payload.timestamp,
        &payload.nonce,
        &payload.agent_version,
        &message,
        &payload.signature,
        client_cert,
    )
    .await?;

    let Some(mut job) = NodeJob::query()
        .filter(NodeJob::id.eq(payload.job_id) & NodeJob::node_id.eq(node.id))
        .first()
        .await?
    else {
        return Err(laravel::abort_with(404, "This node has no such job."));
    };

    // Idempotent completion: a repeated report for a finished job does not change it again.
    if matches!(job.status.as_str(), "completed" | "failed") {
        return Ok(Json(json!(CompleteJobResponse {
            ok: true,
            job_id: job.id,
            status: job.status,
            will_retry: false,
        })));
    }

    if let Some(expected) = job.idempotency_key.as_deref()
        && expected != payload.idempotency_key
    {
        return Err(laravel::abort_with(409, "The idempotency key does not match the job."));
    }

    for entry in &payload.logs {
        create!(NodeJobLog {
            node_job_id: job.id,
            level: &entry.level,
            message: &entry.message,
            created_at: Some(laravel::now()),
        })
        .await?;
    }

    let max_attempts = if job.max_attempts == 0 {
        DEFAULT_MAX_ATTEMPTS
    } else {
        job.max_attempts
    };

    let will_retry = payload.status == "failed" && job.attempts < max_attempts;
    let (status, completed_at) = match payload.status.as_str() {
        "completed" => ("completed", Some(laravel::now())),
        _ if will_retry => ("pending", None),
        _ => ("failed", Some(laravel::now())),
    };

    let output = payload.output.clone();
    let error = payload.error.clone();
    create!(NodeJobLog {
        node_job_id: job.id,
        level: if status == "completed" {
            "info"
        } else if will_retry {
            "warn"
        } else {
            "error"
        },
        message: &match (&output, &error) {
            (_, Some(error)) => error.clone(),
            (Some(output), None) => output.clone(),
            (None, None) => format!("Agent reported status {}.", payload.status),
        },
        created_at: Some(laravel::now()),
    })
    .await?;

    let kind = job.kind.clone();
    let job_payload = job.payload.clone();

    update!(job {
        status,
        output,
        error,
        completed_at,
        available_at: None::<Timestamp>,
    })
    .await?;

    crate::support::ssl::apply_job_result(
        &kind,
        job_payload.as_deref(),
        status == "completed",
        will_retry,
        job.output.as_deref(),
        job.error.as_deref(),
    )
    .await?;

    crate::support::databases::apply_job_result(&kind, job_payload.as_deref(), status == "completed", will_retry)
        .await?;

    crate::support::monitoring::apply_job_result(
        &kind,
        job_payload.as_deref(),
        status == "completed",
        will_retry,
        job.output.as_deref(),
    )
    .await?;

    crate::support::cron::apply_job_result(&kind, job_payload.as_deref(), status == "completed", will_retry)
        .await?;

    crate::support::backups::apply_job_result(
        &kind,
        job_payload.as_deref(),
        status == "completed",
        will_retry,
        job.output.as_deref(),
    )
    .await?;

    Ok(Json(json!(CompleteJobResponse {
        ok: true,
        job_id: job.id,
        status: status.to_owned(),
        will_retry,
    })))
}
