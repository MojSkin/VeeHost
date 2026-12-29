//! Shared VeeHost node agent protocol: message schema, canonical signing inputs,
//! job allowlist and Ed25519 signatures.
//!
//! The control plane and the node agent both depend on this crate, so a change
//! to the protocol schema or a canonical message is made in one place only.

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Protocol version. The major part must match between the control plane and the agent.
pub const PROTOCOL_VERSION: u32 = 1;

/// Maximum accepted clock difference for signed requests, in seconds.
pub const CLOCK_SKEW_SECONDS: i64 = 300;

/// Job kinds the agent is allowed to run. Anything else is rejected.
pub const JOB_KINDS: &[&str] = &[
    "noop.ping",
    "nginx.apply_site",
    "php_fpm.apply_pool",
    "ssl.issue",
    "ssl.renew",
    "ssl.deploy",
    "database.create",
    "database.delete",
    "database.backup",
    "database.restore",
    "database.export",
    "database.import",
    "database_user.create",
    "database_user.delete",
    "database_user.rotate_password",
    "database_grant.add",
    "database_grant.revoke",
    "database_sqlite.create",
    "process.create",
    "process.start",
    "process.stop",
    "process.restart",
    "process.logs",
    "monitoring.health",
    "cron.apply",
    "cron.run",
    "backup.create",
    "backup.restore",
    "backup.delete",
];

/// Default heartbeat interval in seconds.
pub const HEARTBEAT_INTERVAL_SECONDS: u64 = 30;

/// Default maximum attempts for a job before it is marked failed.
pub const DEFAULT_MAX_ATTEMPTS: u32 = 3;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct JobLogEntry {
    pub level: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnrollRequest {
    pub node: String,
    pub token: String,
    pub public_key: String,
    pub agent_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnrollResponse {
    pub protocol_version: u32,
    pub signing_public_key: String,
    pub heartbeat_interval_seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HeartbeatMetrics {
    pub cpu_percent: Option<i32>,
    pub memory_percent: Option<i32>,
    pub disk_percent: Option<i32>,
    pub load_1: Option<i32>,
    pub load_5: Option<i32>,
    pub load_15: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeartbeatRequest {
    pub node: String,
    pub timestamp: i64,
    pub nonce: String,
    pub agent_version: String,
    pub signature: String,
    pub hostname: Option<String>,
    pub ip_address: Option<String>,
    #[serde(default)]
    pub metrics: Option<HeartbeatMetrics>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeartbeatResponse {
    pub status: String,
    pub protocol_version: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClaimRequest {
    pub node: String,
    pub timestamp: i64,
    pub nonce: String,
    pub agent_version: String,
    pub signature: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobDescriptor {
    pub id: u64,
    pub kind: String,
    pub payload: Option<String>,
    pub idempotency_key: String,
    pub attempts: u32,
    pub max_attempts: u32,
    pub signature: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClaimResponse {
    pub protocol_version: u32,
    pub job: Option<JobDescriptor>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompleteJobRequest {
    pub node: String,
    pub timestamp: i64,
    pub nonce: String,
    pub agent_version: String,
    pub signature: String,
    pub job_id: u64,
    pub idempotency_key: String,
    pub status: String,
    pub output: Option<String>,
    pub error: Option<String>,
    pub logs: Vec<JobLogEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompleteJobResponse {
    pub ok: bool,
    pub job_id: u64,
    pub status: String,
    pub will_retry: bool,
}

pub fn is_supported_job_kind(kind: &str) -> bool {
    JOB_KINDS.contains(&kind)
}

pub fn sha256_hex(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        hex.push_str(&format!("{byte:02x}"));
    }
    hex
}

fn option_hash(value: &Option<String>) -> String {
    match value {
        Some(value) => sha256_hex(value),
        None => "none".to_owned(),
    }
}

pub fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

/// Canonical input the control plane signs for a queued job.
pub fn job_signing_input(job_id: u64, idempotency_key: &str, kind: &str, payload: &Option<String>) -> String {
    format!(
        "veehost.job.v1\n{job_id}\n{idempotency_key}\n{kind}\n{}",
        payload.as_deref().unwrap_or("")
    )
}

pub fn heartbeat_signing_input(
    node: &str,
    timestamp: i64,
    nonce: &str,
    agent_version: &str,
    hostname: &Option<String>,
    ip_address: &Option<String>,
) -> String {
    format!(
        "veehost.request.v1\nPOST\n/api/node/heartbeat\n{node}\n{timestamp}\n{nonce}\n{agent_version}\n{}\n{}",
        hostname.as_deref().unwrap_or(""),
        ip_address.as_deref().unwrap_or("")
    )
}

pub fn claim_signing_input(node: &str, timestamp: i64, nonce: &str, agent_version: &str) -> String {
    format!("veehost.request.v1\nPOST\n/api/node/jobs/claim\n{node}\n{timestamp}\n{nonce}\n{agent_version}")
}

#[allow(clippy::too_many_arguments)]
pub fn complete_signing_input(
    node: &str,
    timestamp: i64,
    nonce: &str,
    agent_version: &str,
    job_id: u64,
    idempotency_key: &str,
    status: &str,
    output: &Option<String>,
    error: &Option<String>,
    logs: &[JobLogEntry],
) -> String {
    let logs_json = serde_json::to_string(logs).unwrap_or_default();
    format!(
        "veehost.request.v1\nPOST\n/api/node/jobs/complete\n{node}\n{timestamp}\n{nonce}\n{agent_version}\n{job_id}\n{idempotency_key}\n{status}\n{}\n{}\n{}",
        option_hash(output),
        option_hash(error),
        sha256_hex(&logs_json)
    )
}

pub fn generate_keypair() -> Result<(String, String), String> {
    let signing_key = SigningKey::generate(&mut OsRng);

    Ok((
        B64.encode(signing_key.to_bytes()),
        B64.encode(signing_key.verifying_key().to_bytes()),
    ))
}

pub fn public_key_from_seed(seed_base64: &str) -> Result<String, String> {
    let signing_key = parse_signing_key(seed_base64)?;

    Ok(B64.encode(signing_key.verifying_key().to_bytes()))
}

pub fn valid_public_key(public_key_base64: &str) -> bool {
    let Ok(bytes) = B64.decode(public_key_base64.trim()) else {
        return false;
    };
    let Ok(bytes): Result<[u8; 32], _> = bytes.try_into() else {
        return false;
    };

    VerifyingKey::from_bytes(&bytes).is_ok()
}

pub fn sign_base64(seed_base64: &str, message: &str) -> Result<String, String> {
    let signing_key = parse_signing_key(seed_base64)?;

    Ok(B64.encode(signing_key.sign(message.as_bytes()).to_bytes()))
}

pub fn verify_base64(public_key_base64: &str, message: &str, signature_base64: &str) -> bool {
    let Ok(key_bytes) = B64.decode(public_key_base64.trim()) else {
        return false;
    };
    let Ok(key_bytes): Result<[u8; 32], _> = key_bytes.try_into() else {
        return false;
    };
    let Ok(verifying_key) = VerifyingKey::from_bytes(&key_bytes) else {
        return false;
    };
    let Ok(signature_bytes) = B64.decode(signature_base64.trim()) else {
        return false;
    };
    let Ok(signature_bytes): Result<[u8; 64], _> = signature_bytes.try_into() else {
        return false;
    };

    verifying_key
        .verify(message.as_bytes(), &Signature::from_bytes(&signature_bytes))
        .is_ok()
}

pub fn random_hex(bytes: usize) -> String {
    let mut buffer = vec![0_u8; bytes];
    OsRng.fill_bytes(&mut buffer);

    buffer.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn parse_signing_key(seed_base64: &str) -> Result<SigningKey, String> {
    let bytes = B64
        .decode(seed_base64.trim())
        .map_err(|_| "Signing key is not valid base64.".to_owned())?;
    let bytes: [u8; 32] = bytes
        .try_into()
        .map_err(|_| "Signing key must be 32 bytes.".to_owned())?;

    Ok(SigningKey::from_bytes(&bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signatures_verify_only_for_the_right_key_and_message() {
        let (seed, public_key) = generate_keypair().expect("keypair");
        let message = job_signing_input(7, "key-7", "noop.ping", &Some("{}".to_owned()));
        let signature = sign_base64(&seed, &message).expect("signature");

        assert!(verify_base64(&public_key, &message, &signature));
        assert!(!verify_base64(&public_key, &format!("{message}x"), &signature));

        let (other_seed, _) = generate_keypair().expect("keypair");
        let other_signature = sign_base64(&other_seed, &message).expect("signature");
        assert!(!verify_base64(&public_key, &message, &other_signature));
    }

    #[test]
    fn keypairs_and_public_keys_match() {
        let (seed, public_key) = generate_keypair().expect("keypair");

        assert_eq!(public_key_from_seed(&seed).expect("public key"), public_key);
        assert!(valid_public_key(&public_key));
        assert!(!valid_public_key("not-a-key"));
    }

    #[test]
    fn random_hex_has_the_requested_size_and_differs() {
        let first = random_hex(16);
        let second = random_hex(16);

        assert_eq!(first.len(), 32);
        assert_ne!(first, second);
    }

    #[test]
    fn job_allowlist_is_explicit() {
        assert!(is_supported_job_kind("noop.ping"));
        assert!(is_supported_job_kind("ssl.issue"));
        assert!(is_supported_job_kind("ssl.renew"));
        assert!(is_supported_job_kind("ssl.deploy"));
        assert!(is_supported_job_kind("database.create"));
        assert!(is_supported_job_kind("database.delete"));
        assert!(is_supported_job_kind("database_user.create"));
        assert!(is_supported_job_kind("database_user.delete"));
        assert!(is_supported_job_kind("database_user.rotate_password"));
        assert!(is_supported_job_kind("database_grant.add"));
        assert!(is_supported_job_kind("database_grant.revoke"));
        assert!(is_supported_job_kind("database_sqlite.create"));
        assert!(is_supported_job_kind("monitoring.health"));
        assert!(is_supported_job_kind("cron.apply"));
        assert!(is_supported_job_kind("cron.run"));
        assert!(is_supported_job_kind("backup.create"));
        assert!(is_supported_job_kind("backup.restore"));
        assert!(is_supported_job_kind("backup.delete"));
        assert!(!is_supported_job_kind("shell.exec"));
    }
}
