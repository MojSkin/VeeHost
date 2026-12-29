//! VeeHost node agent.
//!
//! On first start the agent exchanges a one-time bootstrap token for a local Ed25519 signing key.
//! Every later request is signed with that key, and every claimed job is verified against the
//! control-plane signing key before it runs.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::json;
use veehost_protocol::{
    ClaimRequest, ClaimResponse, CompleteJobRequest, CompleteJobResponse, EnrollRequest, EnrollResponse,
    HeartbeatRequest, HeartbeatResponse, JobDescriptor, JobLogEntry, PROTOCOL_VERSION, claim_signing_input,
    complete_signing_input, generate_keypair, heartbeat_signing_input, is_supported_job_kind, job_signing_input,
    random_hex, sha256_hex, sign_base64, unix_now, verify_base64,
};

const AGENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const DEFAULT_INTERVAL_SECONDS: u64 = 30;
const MAX_JOBS_PER_CYCLE: usize = 10;

const HELP: &str = "\
veehost-agent - VeeHost node agent

Usage:
  veehost-agent --server <url> --node <name> [--token <token>] [--key-file <path>] [--interval <seconds>] [--once]

Options:
  --server <url>       Base URL of the control plane, for example https://panel.example.com
  --node <name>        Node name created with `veehost:register-node`
  --token <token>      One-time bootstrap token. Needed only for the first enrollment.
  --key-file <path>    File that stores the agent key and server public key (default veehost-agent.key)
  --interval <seconds> Seconds between cycles (default 30)
  --once               Run one heartbeat and job cycle, then exit
  -h, --help           Show this help
  --version            Print the agent version";

struct Config {
    server: String,
    node: String,
    token: Option<String>,
    key_file: PathBuf,
    interval: u64,
    once: bool,
}

#[derive(Debug, Serialize, Deserialize)]
struct AgentState {
    private_key: String,
    server_public_key: String,
}

fn main() -> ExitCode {
    let config = match parse_args(std::env::args().skip(1)) {
        Ok(Some(config)) => config,
        Ok(None) => return ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}\n\n{HELP}");
            return ExitCode::from(2);
        }
    };

    let state = match load_or_enroll(&config) {
        Ok(state) => state,
        Err(error) => {
            eprintln!("agent enrollment failed: {error}");
            return ExitCode::FAILURE;
        }
    };

    loop {
        match cycle(&config, &state) {
            Ok(reported) => {
                println!("node {} heartbeat ok, jobs handled: {reported}", config.node);
            }
            Err(error) if config.once => {
                eprintln!("agent cycle failed: {error}");
                return ExitCode::FAILURE;
            }
            Err(error) => {
                eprintln!("agent cycle failed: {error}");
            }
        }

        if config.once {
            return ExitCode::SUCCESS;
        }

        std::thread::sleep(Duration::from_secs(config.interval));
    }
}

fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Option<Config>, String> {
    let mut server = None;
    let mut node = None;
    let mut token = None;
    let mut key_file = PathBuf::from("veehost-agent.key");
    let mut interval = DEFAULT_INTERVAL_SECONDS;
    let mut once = false;
    let mut args = args.into_iter();

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--version" => {
                println!("veehost-agent {AGENT_VERSION}");
                return Ok(None);
            }
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(None);
            }
            "--once" => once = true,
            "--server" => server = Some(args.next().ok_or_else(|| "--server needs a value".to_owned())?),
            "--node" => node = Some(args.next().ok_or_else(|| "--node needs a value".to_owned())?),
            "--token" => token = Some(args.next().ok_or_else(|| "--token needs a value".to_owned())?),
            "--key-file" => key_file = PathBuf::from(args.next().ok_or_else(|| "--key-file needs a value".to_owned())?),
            "--interval" => {
                let value = args.next().ok_or_else(|| "--interval needs a value".to_owned())?;
                interval = value
                    .parse()
                    .ok()
                    .filter(|seconds| *seconds > 0)
                    .ok_or_else(|| "--interval must be a positive number of seconds".to_owned())?;
            }
            other => return Err(format!("Unknown option: {other}")),
        }
    }

    Ok(Some(Config {
        server: server.ok_or_else(|| "--server is required".to_owned())?,
        node: node.ok_or_else(|| "--node is required".to_owned())?,
        token,
        key_file,
        interval,
        once,
    }))
}

fn endpoint(server: &str, path: &str) -> String {
    format!("{}/{}", server.trim_end_matches('/'), path.trim_start_matches('/'))
}

fn post<T: Serialize, R: DeserializeOwned>(config: &Config, path: &str, body: &T) -> Result<R, String> {
    let url = endpoint(&config.server, path);
    let mut response = ureq::post(&url)
        .send_json(body)
        .map_err(|error| format!("{url}: {error}"))?;
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|error| format!("{url}: {error}"))?;

    serde_json::from_str(&text).map_err(|error| format!("{url}: invalid response: {error}"))
}

fn load_or_enroll(config: &Config) -> Result<AgentState, String> {
    if Path::exists(&config.key_file) {
        let text = fs::read_to_string(&config.key_file)
            .map_err(|error| format!("cannot read key file {}: {error}", config.key_file.display()))?;

        return serde_json::from_str(&text)
            .map_err(|error| format!("invalid key file {}: {error}", config.key_file.display()));
    }

    let Some(token) = config.token.as_deref() else {
        return Err(format!(
            "no key file at {} and no --token given for enrollment",
            config.key_file.display()
        ));
    };

    let (private_key, public_key) = generate_keypair()?;
    let response: EnrollResponse = post(
        config,
        "/api/node/enroll",
        &EnrollRequest {
            node: config.node.clone(),
            token: token.to_owned(),
            public_key,
            agent_version: AGENT_VERSION.to_owned(),
        },
    )?;

    if response.protocol_version != PROTOCOL_VERSION {
        return Err(format!(
            "control plane uses protocol version {}, this agent uses {PROTOCOL_VERSION}",
            response.protocol_version
        ));
    }

    let state = AgentState {
        private_key,
        server_public_key: response.signing_public_key,
    };
    let text = serde_json::to_string_pretty(&state).map_err(|error| error.to_string())?;
    fs::write(&config.key_file, text).map_err(|error| format!("cannot write key file: {error}"))?;
    restrict_key_file(&config.key_file);
    println!(
        "enrolled node {} (heartbeat interval {}s)",
        config.node, response.heartbeat_interval_seconds
    );

    Ok(state)
}

#[cfg(unix)]
fn restrict_key_file(path: &Path) {
    use std::os::unix::fs::PermissionsExt;

    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
fn restrict_key_file(_path: &Path) {}

fn cycle(config: &Config, state: &AgentState) -> Result<usize, String> {
    heartbeat(config, state)?;

    let mut handled = 0;
    for _ in 0..MAX_JOBS_PER_CYCLE {
        let Some(job) = claim(config, state)? else {
            break;
        };

        run_job(config, state, &job)?;
        handled += 1;
    }

    Ok(handled)
}

fn heartbeat(config: &Config, state: &AgentState) -> Result<(), String> {
    let timestamp = unix_now();
    let nonce = random_hex(16);
    let hostname = local_hostname();
    let ip_address = None;
    let message = heartbeat_signing_input(&config.node, timestamp, &nonce, AGENT_VERSION, &hostname, &ip_address);
    let signature = sign_base64(&state.private_key, &message)?;

    let response: HeartbeatResponse = post(
        config,
        "/api/node/heartbeat",
        &HeartbeatRequest {
            node: config.node.clone(),
            timestamp,
            nonce,
            agent_version: AGENT_VERSION.to_owned(),
            signature,
            hostname,
            ip_address,
            metrics: None,
        },
    )?;

    if response.protocol_version != PROTOCOL_VERSION {
        return Err("control plane protocol version changed; update the agent".to_owned());
    }

    Ok(())
}

fn claim(config: &Config, state: &AgentState) -> Result<Option<JobDescriptor>, String> {
    let timestamp = unix_now();
    let nonce = random_hex(16);
    let message = claim_signing_input(&config.node, timestamp, &nonce, AGENT_VERSION);
    let signature = sign_base64(&state.private_key, &message)?;

    let response: ClaimResponse = post(
        config,
        "/api/node/jobs/claim",
        &ClaimRequest {
            node: config.node.clone(),
            timestamp,
            nonce,
            agent_version: AGENT_VERSION.to_owned(),
            signature,
        },
    )?;

    if response.protocol_version != PROTOCOL_VERSION {
        return Err("control plane protocol version changed; update the agent".to_owned());
    }

    Ok(response.job)
}

fn run_job(config: &Config, state: &AgentState, job: &JobDescriptor) -> Result<(), String> {
    let expected = job_signing_input(job.id, &job.idempotency_key, &job.kind, &job.payload);

    let (status, output, error, logs) = if verify_base64(&state.server_public_key, &expected, &job.signature) {
        execute(&job.kind, job.payload.as_deref().unwrap_or("{}"))
    } else {
        (
            "failed",
            None,
            Some("The job signature is not valid for this control plane.".to_owned()),
            vec![JobLogEntry {
                level: "error".to_owned(),
                message: "Rejected a job with an invalid signature.".to_owned(),
            }],
        )
    };

    let timestamp = unix_now();
    let nonce = random_hex(16);
    let message = complete_signing_input(
        &config.node,
        timestamp,
        &nonce,
        AGENT_VERSION,
        job.id,
        &job.idempotency_key,
        status,
        &output,
        &error,
        &logs,
    );
    let signature = sign_base64(&state.private_key, &message)?;

    let response: CompleteJobResponse = post(
        config,
        "/api/node/jobs/complete",
        &CompleteJobRequest {
            node: config.node.clone(),
            timestamp,
            nonce,
            agent_version: AGENT_VERSION.to_owned(),
            signature,
            job_id: job.id,
            idempotency_key: job.idempotency_key.clone(),
            status: status.to_owned(),
            output,
            error,
            logs,
        },
    )?;

    println!(
        "job {} ({}) -> {}{}",
        job.id,
        job.kind,
        response.status,
        if response.will_retry { " (will retry)" } else { "" }
    );

    Ok(())
}

/// Run one allowlisted job kind. Unknown kinds are reported as failed and never executed.
fn failed(error: String) -> (&'static str, Option<String>, Option<String>, Vec<JobLogEntry>) {
    (
        "failed",
        None,
        Some(error.clone()),
        vec![JobLogEntry {
            level: "error".to_owned(),
            message: error,
        }],
    )
}

#[derive(Deserialize)]
struct ApplyConfigPayload {
    path: String,
    config: String,
    #[serde(default)]
    checksum: Option<String>,
}

/// Write an allowlisted Nginx or PHP-FPM config file and validate it with the server tool.
fn apply_config(kind: &str, payload: &str) -> (&'static str, Option<String>, Option<String>, Vec<JobLogEntry>) {
    let parsed: ApplyConfigPayload = match serde_json::from_str(payload) {
        Ok(value) => value,
        Err(_) => return failed("The config job payload is not valid.".to_owned()),
    };

    if parsed.path.is_empty() || parsed.path.len() > 512 || parsed.path.contains("..") || !parsed.path.starts_with('/')
    {
        return failed("The config path is not allowed.".to_owned());
    }

    if parsed.config.len() > 256 * 1024 || parsed.config.contains('\0') {
        return failed("The config content is not valid.".to_owned());
    }

    if let Some(expected) = parsed.checksum.as_deref()
        && sha256_hex(&parsed.config) != expected
    {
        return failed("The config checksum does not match.".to_owned());
    }

    let (env_key, default_base, check_args): (&str, &str, &[&str]) = match kind {
        "nginx.apply_site" => ("VEEHOST_NGINX_SITES_DIR", "/etc/nginx/veehost", &["-t"]),
        "php_fpm.apply_pool" => ("VEEHOST_PHP_FPM_DIR", "/etc/php", &["-t"]),
        _ => return failed(format!("Unsupported config job kind: {kind}")),
    };

    let base = std::env::var(env_key).unwrap_or_else(|_| default_base.to_owned());
    let target = Path::new(&parsed.path);
    if !target.starts_with(&base) {
        return failed("The config path is outside the allowed directory.".to_owned());
    }

    if let Some(parent) = target.parent()
        && let Err(error) = fs::create_dir_all(parent)
    {
        return failed(format!("Could not create the config directory: {error}"));
    }

    let previous = fs::read(target).ok();
    if let Err(error) = fs::write(target, &parsed.config) {
        return failed(format!("Could not write the config file: {error}"));
    }

    let binary = if kind == "nginx.apply_site" { "nginx" } else { "php-fpm" };
    let check = Command::new(binary).args(check_args).output();
    let ok = matches!(&check, Ok(output) if output.status.success());

    if !ok {
        match previous {
            Some(content) => {
                let _ = fs::write(target, content);
            }
            None => {
                let _ = fs::remove_file(target);
            }
        }
        let detail = match check {
            Ok(output) => String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            Err(error) => error.to_string(),
        };
        return failed(format!("Config validation failed: {detail}"));
    }

    if kind == "nginx.apply_site" {
        let _ = Command::new("nginx").args(["-s", "reload"]).output();
    }

    (
        "completed",
        Some(json!({ "path": parsed.path, "checksum": sha256_hex(&parsed.config) }).to_string()),
        None,
        vec![JobLogEntry {
            level: "info".to_owned(),
            message: format!("{kind} applied to {}", parsed.path),
        }],
    )
}

#[derive(Deserialize)]
struct SslPayload {
    domain: String,
    #[serde(default)]
    provider: Option<String>,
}

fn valid_ssl_domain(domain: &str) -> bool {
    let domain = domain.trim();

    if domain.is_empty() || domain.len() > 253 || !domain.contains('.') {
        return false;
    }

    domain.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .chars()
                .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-')
    })
}

fn ssl_args(kind: &str, domain: &str) -> Vec<String> {
    let mut args: Vec<String> = match kind {
        "ssl.issue" => vec![
            "certonly".to_owned(),
            "--nginx".to_owned(),
            "-d".to_owned(),
            domain.to_owned(),
            "--non-interactive".to_owned(),
            "--agree-tos".to_owned(),
            "--keep-until-expiring".to_owned(),
        ],
        _ => vec![
            "renew".to_owned(),
            "--cert-name".to_owned(),
            domain.to_owned(),
            "--non-interactive".to_owned(),
        ],
    };
    args.push("--no-self-upgrade".to_owned());
    args
}

/// Run an SSL issue or renew job through the configured certificate tool.
fn run_ssl_job_with<F>(
    kind: &str,
    payload: &str,
    runner: F,
) -> (&'static str, Option<String>, Option<String>, Vec<JobLogEntry>)
where
    F: FnOnce(&str, &[String]) -> Result<(bool, String, String), String>,
{
    let parsed: SslPayload = match serde_json::from_str(payload) {
        Ok(value) => value,
        Err(_) => return failed("The SSL job payload is not valid.".to_owned()),
    };

    let domain = parsed.domain.trim().to_ascii_lowercase();
    if !valid_ssl_domain(&domain) {
        return failed("The SSL domain is not valid.".to_owned());
    }

    if let Some(provider) = parsed
        .provider
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        && !provider.eq_ignore_ascii_case("letsencrypt")
    {
        return failed("The certificate provider is not supported.".to_owned());
    }

    let binary = std::env::var("VEEHOST_CERTBOT_BIN")
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "certbot".to_owned());
    let args = ssl_args(kind, &domain);

    match runner(&binary, &args) {
        Ok((true, stdout, _stderr)) => {
            let detail: String = stdout.trim().chars().take(2048).collect();
            (
                "completed",
                Some(json!({ "domain": domain, "kind": kind, "detail": detail }).to_string()),
                None,
                vec![JobLogEntry {
                    level: "info".to_owned(),
                    message: format!("{kind} completed for {domain}"),
                }],
            )
        }
        Ok((false, _stdout, stderr)) => {
            let detail: String = stderr.trim().chars().take(2048).collect();
            failed(format!("The certificate command failed: {detail}"))
        }
        Err(error) => failed(format!("Could not run the certificate tool: {error}")),
    }
}

fn run_ssl_job(kind: &str, payload: &str) -> (&'static str, Option<String>, Option<String>, Vec<JobLogEntry>) {
    run_ssl_job_with(kind, payload, |binary, args| {
        Command::new(binary)
            .args(args)
            .output()
            .map(|output| {
                (
                    output.status.success(),
                    String::from_utf8_lossy(&output.stdout).into_owned(),
                    String::from_utf8_lossy(&output.stderr).into_owned(),
                )
            })
            .map_err(|error| error.to_string())
    })
}

fn execute(kind: &str, payload: &str) -> (&'static str, Option<String>, Option<String>, Vec<JobLogEntry>) {
    if !is_supported_job_kind(kind) {
        let error = format!("Unsupported job kind: {kind}");

        return (
            "failed",
            None,
            Some(error.clone()),
            vec![JobLogEntry {
                level: "error".to_owned(),
                message: error,
            }],
        );
    }

    match kind {
        "noop.ping" => (
            "completed",
            Some(json!({ "pong": true }).to_string()),
            None,
            vec![JobLogEntry {
                level: "info".to_owned(),
                message: "noop.ping completed".to_owned(),
            }],
        ),
        "nginx.apply_site" | "php_fpm.apply_pool" => apply_config(kind, payload),
        "ssl.issue" | "ssl.renew" => run_ssl_job(kind, payload),
        other => (
            "failed",
            None,
            Some(format!("Unsupported job kind: {other}")),
            Vec::new(),
        ),
    }
}

fn local_hostname() -> Option<String> {
    std::env::var("HOSTNAME")
        .ok()
        .or_else(|| std::env::var("COMPUTERNAME").ok())
        .map(|value| value.trim().chars().take(255).collect::<String>())
        .filter(|value| !value.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> Config {
        Config {
            server: "https://panel.example.com/".to_owned(),
            node: "node-1".to_owned(),
            token: None,
            key_file: PathBuf::from("test-agent.key"),
            interval: DEFAULT_INTERVAL_SECONDS,
            once: true,
        }
    }

    #[test]
    fn builds_endpoints_without_double_slashes() {
        assert_eq!(
            endpoint("https://panel.example.com/", "/api/node/heartbeat"),
            "https://panel.example.com/api/node/heartbeat"
        );
        assert_eq!(
            endpoint("https://panel.example.com", "api/node/heartbeat"),
            "https://panel.example.com/api/node/heartbeat"
        );
    }

    #[test]
    fn parses_arguments_and_requires_server_and_node() {
        let parsed = parse_args([
            "--server".to_owned(),
            "http://127.0.0.1:8000".to_owned(),
            "--node".to_owned(),
            "node-1".to_owned(),
            "--once".to_owned(),
        ])
        .expect("arguments parse")
        .expect("config is present");

        assert_eq!(parsed.server, "http://127.0.0.1:8000");
        assert_eq!(parsed.node, "node-1");
        assert_eq!(parsed.interval, DEFAULT_INTERVAL_SECONDS);
        assert!(parsed.once);
        assert!(parse_args(["--node".to_owned(), "node-1".to_owned()]).is_err());
    }

    #[test]
    fn runs_ping_jobs_and_rejects_unknown_kinds() {
        let (status, output, error, logs) = execute("noop.ping", "{}");
        assert_eq!(status, "completed");
        assert!(output.expect("output").contains("\"pong\":true"));
        assert!(error.is_none());
        assert_eq!(logs.len(), 1);

        let (status, _, error, _) = execute("shell.exec", "rm -rf /");
        assert_eq!(status, "failed");
        assert!(error.expect("error").contains("Unsupported job kind"));
    }

    #[test]
    fn ssl_jobs_validate_payload_domain_and_provider() {
        let (status, _, error, _) = execute("ssl.issue", "{}");
        assert_eq!(status, "failed");
        assert!(error.expect("error").contains("payload"));

        let payload = json!({ "domain": "bad domain" }).to_string();
        let (status, _, error, _) = execute("ssl.issue", &payload);
        assert_eq!(status, "failed");
        assert!(error.expect("error").contains("domain"));

        let payload = json!({ "domain": "example.com", "provider": "other" }).to_string();
        let (status, _, error, _) = execute("ssl.renew", &payload);
        assert_eq!(status, "failed");
        assert!(error.expect("error").contains("provider"));
    }

    #[test]
    fn ssl_jobs_run_certbot_commands_for_issue_and_renew() {
        let issue_payload = json!({
            "certificate_id": 1,
            "website_id": 2,
            "domain_id": 3,
            "domain": "Example.COM",
            "provider": "letsencrypt"
        })
        .to_string();

        let (status, output, error, logs) = run_ssl_job_with("ssl.issue", &issue_payload, |binary, args| {
            assert!(!binary.is_empty());
            assert_eq!(args[0], "certonly");
            assert!(args.contains(&"--nginx".to_owned()));
            assert!(args.contains(&"example.com".to_owned()));
            assert!(args.contains(&"--non-interactive".to_owned()));
            Ok((true, "issued".to_owned(), String::new()))
        });
        assert_eq!(status, "completed");
        assert!(output.expect("output").contains("example.com"));
        assert!(error.is_none());
        assert_eq!(logs.len(), 1);

        let renew_payload = json!({ "certificate_id": 1, "domain": "example.com" }).to_string();
        let (status, output, error, logs) = run_ssl_job_with("ssl.renew", &renew_payload, |_binary, args| {
            assert_eq!(args[0], "renew");
            assert!(args.contains(&"--cert-name".to_owned()));
            assert!(args.contains(&"example.com".to_owned()));
            Ok((true, "renewed".to_owned(), String::new()))
        });
        assert_eq!(status, "completed");
        assert!(output.expect("output").contains("renewed"));
        assert!(error.is_none());
        assert_eq!(logs.len(), 1);

        let (status, output, error, _) = run_ssl_job_with("ssl.issue", &issue_payload, |_binary, _args| {
            Ok((false, String::new(), "certificate failed".to_owned()))
        });
        assert_eq!(status, "failed");
        assert!(output.is_none());
        assert!(error.expect("error").contains("certificate failed"));

        let (status, _, error, _) =
            run_ssl_job_with(
                "ssl.issue",
                &issue_payload,
                |_binary, _args| Err("not found".to_owned()),
            );
        assert_eq!(status, "failed");
        assert!(error.expect("error").contains("not found"));
    }

    #[test]
    fn rejects_jobs_with_a_tampered_signature() {
        let (server_seed, server_public_key) = generate_keypair().expect("server keypair");
        let job = JobDescriptor {
            id: 4,
            kind: "noop.ping".to_owned(),
            payload: Some("{}".to_owned()),
            idempotency_key: "key-4".to_owned(),
            attempts: 1,
            max_attempts: 3,
            signature: String::new(),
        };
        let message = job_signing_input(job.id, &job.idempotency_key, &job.kind, &job.payload);
        let signature = sign_base64(&server_seed, &message).expect("signature");

        assert!(verify_base64(&server_public_key, &message, &signature));
        let tampered = job_signing_input(
            job.id,
            &job.idempotency_key,
            &job.kind,
            &Some("{\"evil\":true}".to_owned()),
        );
        assert!(!verify_base64(&server_public_key, &tampered, &signature));
    }

    #[test]
    fn missing_key_file_and_token_fails_enrollment() {
        let error = load_or_enroll(&config()).expect_err("must fail");

        assert!(error.contains("--token"));
    }

    #[test]
    fn cycle_requires_a_reachable_server() {
        let mut broken = config();
        broken.server = "http://127.0.0.1:9".to_owned();
        let state = AgentState {
            private_key: generate_keypair().expect("keypair").0,
            server_public_key: generate_keypair().expect("keypair").1,
        };

        assert!(cycle(&broken, &state).is_err());
    }
}
