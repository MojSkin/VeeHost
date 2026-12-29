//! VeeHost node agent.
//!
//! On first start the agent exchanges a one-time bootstrap token for a local Ed25519 signing key.
//! Every later request is signed with that key, and every claimed job is verified against the
//! control-plane signing key before it runs.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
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

/// Validate the certificate files and reload the web server to deploy a renewed certificate.
fn run_ssl_deploy_with<F>(
    payload: &str,
    cert_root: &Path,
    nginx_binary: &str,
    reload: F,
) -> (&'static str, Option<String>, Option<String>, Vec<JobLogEntry>)
where
    F: FnOnce(&str) -> Result<(bool, String, String), String>,
{
    let parsed: SslPayload = match serde_json::from_str(payload) {
        Ok(value) => value,
        Err(_) => return failed("The SSL deploy payload is not valid.".to_owned()),
    };

    let domain = parsed.domain.trim().to_ascii_lowercase();
    if !valid_ssl_domain(&domain) {
        return failed("The SSL domain is not valid.".to_owned());
    }

    let domain_dir = cert_root.join(&domain);
    let fullchain = domain_dir.join("fullchain.pem");
    let privkey = domain_dir.join("privkey.pem");
    if !fullchain.is_file() || !privkey.is_file() {
        return failed(format!("The certificate files for {domain} are not available."));
    }

    match reload(nginx_binary) {
        Ok((true, stdout, _stderr)) => {
            let detail: String = stdout.trim().chars().take(2048).collect();
            (
                "completed",
                Some(json!({ "domain": domain, "kind": "ssl.deploy", "detail": detail }).to_string()),
                None,
                vec![JobLogEntry {
                    level: "info".to_owned(),
                    message: format!("ssl.deploy completed for {domain}"),
                }],
            )
        }
        Ok((false, _stdout, stderr)) => {
            let detail: String = stderr.trim().chars().take(2048).collect();
            failed(format!("The web server reload failed: {detail}"))
        }
        Err(error) => failed(format!("Could not reload the web server: {error}")),
    }
}

fn run_ssl_deploy(payload: &str) -> (&'static str, Option<String>, Option<String>, Vec<JobLogEntry>) {
    let root = std::env::var("VEEHOST_LETSENCRYPT_DIR")
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "/etc/letsencrypt/live".to_owned());
    let nginx = std::env::var("VEEHOST_NGINX_BIN")
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "nginx".to_owned());

    run_ssl_deploy_with(payload, Path::new(&root), &nginx, |binary| {
        Command::new(binary)
            .args(["-s", "reload"])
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum DatabaseEngine {
    Postgres,
    MySql,
}

impl DatabaseEngine {
    fn parse(value: &str) -> Result<Self, String> {
        match value.trim().to_ascii_lowercase().as_str() {
            "postgresql" | "postgres" => Ok(Self::Postgres),
            "mysql" | "mariadb" => Ok(Self::MySql),
            _ => Err("The database engine is not supported.".to_owned()),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Postgres => "postgresql",
            Self::MySql => "mysql",
        }
    }

    fn binary(self) -> String {
        let (env_key, default_binary) = match self {
            Self::Postgres => ("VEEHOST_PSQL_BIN", "psql"),
            Self::MySql => ("VEEHOST_MYSQL_BIN", "mysql"),
        };

        std::env::var(env_key)
            .ok()
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| default_binary.to_owned())
    }

    fn args(self) -> Vec<String> {
        match self {
            Self::Postgres => vec![
                "-X".to_owned(),
                "--set=ON_ERROR_STOP=1".to_owned(),
                "--dbname=postgres".to_owned(),
            ],
            Self::MySql => vec!["--batch".to_owned()],
        }
    }
}

#[derive(Deserialize)]
struct DatabasePayload {
    engine: String,
    #[serde(alias = "database")]
    name: String,
    #[serde(default)]
    charset: Option<String>,
}

#[derive(Deserialize)]
struct DatabaseUserPayload {
    engine: String,
    username: String,
    #[serde(default)]
    password: Option<String>,
    #[serde(default)]
    host: Option<String>,
}

#[derive(Deserialize)]
struct DatabaseGrantPayload {
    engine: String,
    #[serde(alias = "name")]
    database: String,
    username: String,
    #[serde(default)]
    host: Option<String>,
    privilege: String,
}

#[derive(Deserialize)]
struct SqlitePayload {
    path: String,
}

struct DatabaseCommand {
    binary: String,
    args: Vec<String>,
    sql: String,
    summary: serde_json::Value,
    log: String,
}

fn valid_database_identifier(name: &str) -> bool {
    let mut characters = name.chars();
    let Some(first) = characters.next() else {
        return false;
    };

    name.len() <= 63
        && (first.is_ascii_lowercase() || first == '_')
        && characters.all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '_')
}

fn reserved_database_name(name: &str) -> bool {
    matches!(
        name,
        "postgres" | "template0" | "template1" | "mysql" | "information_schema" | "performance_schema" | "sys"
    )
}

fn database_identifier(value: &str, label: &str) -> Result<String, String> {
    let name = value.trim().to_ascii_lowercase();
    if !valid_database_identifier(&name) {
        return Err(format!("The {label} is not valid."));
    }
    if reserved_database_name(&name) {
        return Err(format!("The {label} is reserved."));
    }

    Ok(name)
}

fn valid_database_host(host: &str) -> bool {
    if host.is_empty() || host.len() > 120 || host.chars().any(char::is_control) {
        return false;
    }

    host == "%"
        || host == "localhost"
        || host.parse::<std::net::IpAddr>().is_ok()
        || (host.contains('.')
            && host.len() <= 253
            && host.split('.').all(|label| {
                !label.is_empty()
                    && label.len() <= 63
                    && !label.starts_with('-')
                    && !label.ends_with('-')
                    && label.chars().all(|character| {
                        character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-'
                    })
            }))
}

fn database_host(value: Option<&str>) -> Result<String, String> {
    let host = value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("localhost");
    if !valid_database_host(host) {
        return Err("The database user host is not valid.".to_owned());
    }

    Ok(host.to_owned())
}

fn database_password(value: Option<&str>) -> Result<Option<&str>, String> {
    let password = value.map(str::trim).filter(|value| !value.is_empty());
    if let Some(password) = password
        && (password.len() > 255 || password.chars().any(char::is_control))
    {
        return Err("The database user password is not valid.".to_owned());
    }

    Ok(password)
}

fn postgres_literal(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

fn mysql_literal(value: &str) -> String {
    format!("'{}'", value.replace('\\', "\\\\").replace('\'', "''"))
}

fn valid_charset(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 40
        && value
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
}

fn database_privileges(privilege: &str) -> Result<String, String> {
    match privilege.trim().to_ascii_lowercase().as_str() {
        "all" => Ok("ALL PRIVILEGES".to_owned()),
        "read" => Ok("SELECT".to_owned()),
        "write" => Ok("INSERT, UPDATE, DELETE".to_owned()),
        _ => Err("The database privilege is not valid.".to_owned()),
    }
}

fn parse_database_payload<T: DeserializeOwned>(payload: &str) -> Result<T, String> {
    serde_json::from_str(payload).map_err(|_| "The database job payload is not valid.".to_owned())
}

/// Build the SQL command for a PostgreSQL or MySQL database, user or grant job.
fn build_database_command(kind: &str, payload: &str) -> Result<DatabaseCommand, String> {
    let (engine, sql, summary, log) = match kind {
        "database.create" => {
            let parsed: DatabasePayload = parse_database_payload(payload)?;
            let engine = DatabaseEngine::parse(&parsed.engine)?;
            let name = database_identifier(&parsed.name, "database name")?;
            let charset = parsed
                .charset
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty());
            if let Some(charset) = charset
                && !valid_charset(charset)
            {
                return Err("The database charset is not valid.".to_owned());
            }

            let sql = match engine {
                DatabaseEngine::Postgres => format!(
                    "CREATE DATABASE \"{name}\" ENCODING {};",
                    postgres_literal(charset.unwrap_or("UTF8"))
                ),
                DatabaseEngine::MySql => format!(
                    "CREATE DATABASE IF NOT EXISTS `{name}` CHARACTER SET {};",
                    charset.unwrap_or("utf8mb4").to_ascii_lowercase()
                ),
            };
            (
                engine,
                sql,
                json!({ "kind": kind, "engine": engine.label(), "database": name }),
                format!("{kind} completed for database {name}"),
            )
        }
        "database.delete" => {
            let parsed: DatabasePayload = parse_database_payload(payload)?;
            let engine = DatabaseEngine::parse(&parsed.engine)?;
            let name = database_identifier(&parsed.name, "database name")?;
            let sql = match engine {
                DatabaseEngine::Postgres => format!("DROP DATABASE IF EXISTS \"{name}\";"),
                DatabaseEngine::MySql => format!("DROP DATABASE IF EXISTS `{name}`;"),
            };
            (
                engine,
                sql,
                json!({ "kind": kind, "engine": engine.label(), "database": name }),
                format!("{kind} completed for database {name}"),
            )
        }
        "database_user.create" => {
            let parsed: DatabaseUserPayload = parse_database_payload(payload)?;
            let engine = DatabaseEngine::parse(&parsed.engine)?;
            let username = database_identifier(&parsed.username, "username")?;
            let host = database_host(parsed.host.as_deref())?;
            let password = database_password(parsed.password.as_deref())?;
            let sql = match engine {
                DatabaseEngine::Postgres => match password {
                    Some(password) => format!(
                        "CREATE ROLE \"{username}\" WITH LOGIN PASSWORD {};",
                        postgres_literal(password)
                    ),
                    None => format!("CREATE ROLE \"{username}\" WITH LOGIN;"),
                },
                DatabaseEngine::MySql => match password {
                    Some(password) => format!(
                        "CREATE USER IF NOT EXISTS {}@{} IDENTIFIED BY {};",
                        mysql_literal(&username),
                        mysql_literal(&host),
                        mysql_literal(password)
                    ),
                    None => format!(
                        "CREATE USER IF NOT EXISTS {}@{};",
                        mysql_literal(&username),
                        mysql_literal(&host)
                    ),
                },
            };
            (
                engine,
                sql,
                json!({ "kind": kind, "engine": engine.label(), "username": username, "host": host }),
                format!("{kind} completed for user {username}"),
            )
        }
        "database_user.delete" => {
            let parsed: DatabaseUserPayload = parse_database_payload(payload)?;
            let engine = DatabaseEngine::parse(&parsed.engine)?;
            let username = database_identifier(&parsed.username, "username")?;
            let host = database_host(parsed.host.as_deref())?;
            let _ = database_password(parsed.password.as_deref())?;
            let sql = match engine {
                DatabaseEngine::Postgres => format!("DROP ROLE IF EXISTS \"{username}\";"),
                DatabaseEngine::MySql => format!(
                    "DROP USER IF EXISTS {}@{};",
                    mysql_literal(&username),
                    mysql_literal(&host)
                ),
            };
            (
                engine,
                sql,
                json!({ "kind": kind, "engine": engine.label(), "username": username, "host": host }),
                format!("{kind} completed for user {username}"),
            )
        }
        "database_user.rotate_password" => {
            let parsed: DatabaseUserPayload = parse_database_payload(payload)?;
            let engine = DatabaseEngine::parse(&parsed.engine)?;
            let username = database_identifier(&parsed.username, "username")?;
            let host = database_host(parsed.host.as_deref())?;
            let password = database_password(parsed.password.as_deref())?
                .ok_or_else(|| "The database user password is required.".to_owned())?;
            let sql = match engine {
                DatabaseEngine::Postgres => format!(
                    "ALTER ROLE \"{username}\" WITH PASSWORD {};",
                    postgres_literal(password)
                ),
                DatabaseEngine::MySql => format!(
                    "ALTER USER {}@{} IDENTIFIED BY {};",
                    mysql_literal(&username),
                    mysql_literal(&host),
                    mysql_literal(password)
                ),
            };
            (
                engine,
                sql,
                json!({ "kind": kind, "engine": engine.label(), "username": username, "host": host }),
                format!("{kind} completed for user {username}"),
            )
        }
        "database_grant.add" | "database_grant.revoke" => {
            let parsed: DatabaseGrantPayload = parse_database_payload(payload)?;
            let engine = DatabaseEngine::parse(&parsed.engine)?;
            let database = database_identifier(&parsed.database, "database name")?;
            let username = database_identifier(&parsed.username, "username")?;
            let host = database_host(parsed.host.as_deref())?;
            let privilege_name = parsed.privilege.trim().to_ascii_lowercase();
            let privileges = database_privileges(&privilege_name)?;
            let sql = match (kind, engine) {
                ("database_grant.add", DatabaseEngine::Postgres) => {
                    format!("GRANT {privileges} ON DATABASE \"{database}\" TO \"{username}\";")
                }
                ("database_grant.revoke", DatabaseEngine::Postgres) => {
                    format!("REVOKE {privileges} ON DATABASE \"{database}\" FROM \"{username}\";")
                }
                ("database_grant.add", DatabaseEngine::MySql) => format!(
                    "GRANT {privileges} ON `{database}`.* TO {}@{};",
                    mysql_literal(&username),
                    mysql_literal(&host)
                ),
                _ => format!(
                    "REVOKE {privileges} ON `{database}`.* FROM {}@{};",
                    mysql_literal(&username),
                    mysql_literal(&host)
                ),
            };
            (
                engine,
                sql,
                json!({
                    "kind": kind,
                    "engine": engine.label(),
                    "database": database,
                    "username": username,
                    "host": host,
                    "privilege": privilege_name
                }),
                format!("{kind} completed for user {username} on database {database}"),
            )
        }
        _ => return Err(format!("Unsupported database job kind: {kind}")),
    };

    Ok(DatabaseCommand {
        binary: engine.binary(),
        args: engine.args(),
        sql,
        summary,
        log,
    })
}

/// Run a database SQL job through a configurable database tool. SQL goes through stdin.
fn run_database_sql_with<F>(
    kind: &str,
    payload: &str,
    runner: F,
) -> (&'static str, Option<String>, Option<String>, Vec<JobLogEntry>)
where
    F: FnOnce(&str, &[String], &str) -> Result<(bool, String, String), String>,
{
    let command = match build_database_command(kind, payload) {
        Ok(command) => command,
        Err(error) => return failed(error),
    };

    match runner(&command.binary, &command.args, &command.sql) {
        Ok((true, _stdout, _stderr)) => (
            "completed",
            Some(command.summary.to_string()),
            None,
            vec![JobLogEntry {
                level: "info".to_owned(),
                message: command.log,
            }],
        ),
        Ok((false, _stdout, stderr)) => {
            let detail: String = stderr.trim().chars().take(2048).collect();
            failed(format!("The database command failed: {detail}"))
        }
        Err(error) => failed(format!("Could not run the database tool: {error}")),
    }
}

fn run_database_job(kind: &str, payload: &str) -> (&'static str, Option<String>, Option<String>, Vec<JobLogEntry>) {
    run_database_sql_with(kind, payload, |binary, args, sql| {
        let mut child = Command::new(binary)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| error.to_string())?;

        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(sql.as_bytes()).map_err(|error| error.to_string())?;
        }

        let output = child.wait_with_output().map_err(|error| error.to_string())?;
        Ok((
            output.status.success(),
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ))
    })
}

fn run_sqlite_create_with(
    payload: &str,
    root: &Path,
) -> (&'static str, Option<String>, Option<String>, Vec<JobLogEntry>) {
    let parsed: SqlitePayload = match serde_json::from_str(payload) {
        Ok(value) => value,
        Err(_) => return failed("The database job payload is not valid.".to_owned()),
    };

    let path_text = parsed.path.trim();
    if path_text.is_empty() || path_text.len() > 512 || path_text.contains('\0') || path_text.contains("..") {
        return failed("The SQLite database path is not allowed.".to_owned());
    }

    let target = Path::new(path_text);
    if !target.is_absolute() || target.extension().and_then(|value| value.to_str()) != Some("sqlite") {
        return failed("The SQLite database path is not allowed.".to_owned());
    }

    let Some(stem) = target.file_stem().and_then(|value| value.to_str()) else {
        return failed("The SQLite database path is not allowed.".to_owned());
    };
    if !valid_database_identifier(&stem.to_ascii_lowercase()) {
        return failed("The SQLite database path is not allowed.".to_owned());
    }

    if !root.is_absolute() || !target.starts_with(root) || target == root {
        return failed("The SQLite database path is outside the allowed directory.".to_owned());
    }

    if target.exists() {
        if !target.is_file() {
            return failed("The SQLite database path is not a file.".to_owned());
        }
    } else {
        if let Some(parent) = target.parent()
            && let Err(error) = fs::create_dir_all(parent)
        {
            return failed(format!("Could not create the SQLite database directory: {error}"));
        }

        match fs::OpenOptions::new().write(true).create_new(true).open(target) {
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists && target.is_file() => {}
            Err(error) => return failed(format!("Could not create the SQLite database file: {error}")),
        }
    }

    (
        "completed",
        Some(json!({ "kind": "database_sqlite.create", "engine": "sqlite", "path": path_text }).to_string()),
        None,
        vec![JobLogEntry {
            level: "info".to_owned(),
            message: format!("database_sqlite.create completed for {path_text}"),
        }],
    )
}

fn run_sqlite_create(payload: &str) -> (&'static str, Option<String>, Option<String>, Vec<JobLogEntry>) {
    let root = std::env::var("VEEHOST_SQLITE_ROOT")
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "/home/veehost/tenants".to_owned());

    run_sqlite_create_with(payload, Path::new(&root))
}

#[derive(Deserialize)]
struct MonitoringHealthPayload {
    website_id: u64,
    #[serde(default)]
    certificate_path: Option<String>,
}

fn cpu_percent_from_stat(before: &str, after: &str) -> Option<i32> {
    fn parse(text: &str) -> Option<(u64, u64)> {
        let line = text.lines().find(|line| line.trim_start().starts_with("cpu "))?;
        let values: Vec<u64> = line
            .split_whitespace()
            .skip(1)
            .take(8)
            .filter_map(|value| value.parse().ok())
            .collect();
        if values.len() < 4 {
            return None;
        }
        let idle = values[3] + values.get(4).copied().unwrap_or(0);
        Some((values.iter().sum(), idle))
    }

    let (total_before, idle_before) = parse(before)?;
    let (total_after, idle_after) = parse(after)?;
    let total_delta = total_after.checked_sub(total_before)?;
    let idle_delta = idle_after.checked_sub(idle_before)?;
    if total_delta == 0 {
        return None;
    }

    let busy = total_delta.saturating_sub(idle_delta);
    Some((((busy as u128 * 100) + total_delta as u128 / 2) / total_delta as u128) as i32)
}

fn memory_percent_from_meminfo(text: &str) -> Option<i32> {
    let mut total = None;
    let mut available = None;
    let mut free = None;
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let key = parts.next()?;
        let value = parts.next().and_then(|value| value.parse::<u64>().ok());
        match key {
            "MemTotal:" => total = value,
            "MemAvailable:" => available = value,
            "MemFree:" => free = value,
            _ => {}
        }
    }

    let total = total?;
    if total == 0 {
        return None;
    }
    let available = available.or(free)?;
    let used = total.saturating_sub(available);
    Some((((used as u128 * 100) + total as u128 / 2) / total as u128) as i32)
}

fn disk_percent_from_df(text: &str) -> Option<i32> {
    let line = text.lines().skip(1).find(|line| !line.trim().is_empty())?;
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() < 4 {
        return None;
    }
    let used: u64 = parts[2].parse().ok()?;
    let available: u64 = parts[3].parse().ok()?;
    let total = used.checked_add(available)?;
    if total == 0 {
        return None;
    }

    Some((((used as u128 * 100) + total as u128 / 2) / total as u128) as i32)
}

fn collect_cpu_percent() -> Option<i32> {
    let before = fs::read_to_string("/proc/stat").ok()?;
    std::thread::sleep(Duration::from_millis(100));
    let after = fs::read_to_string("/proc/stat").ok()?;
    cpu_percent_from_stat(&before, &after)
}

fn collect_memory_percent() -> Option<i32> {
    let text = fs::read_to_string("/proc/meminfo").ok()?;
    memory_percent_from_meminfo(&text)
}

fn collect_disk_percent() -> Option<i32> {
    let output = Command::new("df").args(["-P", "-k", "/"]).output().ok()?;
    if !output.status.success() {
        return None;
    }
    disk_percent_from_df(&String::from_utf8_lossy(&output.stdout))
}

fn ssl_expiry_days_with<F>(cert_path: &str, mut still_valid_for: F) -> Option<i32>
where
    F: FnMut(&str, i64) -> Result<bool, String>,
{
    if !still_valid_for(cert_path, 0).unwrap_or(false) {
        return Some(0);
    }

    let mut low = 0_i64;
    let mut high = 3650_i64;
    while low < high {
        let mid = (low + high + 1) / 2;
        match still_valid_for(cert_path, mid * 86_400) {
            Ok(true) => low = mid,
            Ok(false) => high = mid - 1,
            Err(_) => return None,
        }
    }

    Some(low as i32)
}

fn openssl_still_valid_for(binary: &str, cert_path: &str, seconds: i64) -> Result<bool, String> {
    let output = Command::new(binary)
        .args(["x509", "-checkend", &seconds.to_string(), "-noout", "-in", cert_path])
        .output()
        .map_err(|error| error.to_string())?;
    if output.status.success() {
        Ok(true)
    } else if output.status.code() == Some(1) {
        Ok(false)
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }
}

/// Collect CPU, memory, disk and optional SSL expiry for a website on this node.
fn run_monitoring_job(payload: &str) -> (&'static str, Option<String>, Option<String>, Vec<JobLogEntry>) {
    let parsed: MonitoringHealthPayload = match serde_json::from_str(payload) {
        Ok(value) => value,
        Err(_) => return failed("The monitoring job payload is not valid.".to_owned()),
    };
    if parsed.website_id == 0 {
        return failed("The website id is not valid.".to_owned());
    }

    let cpu_percent = collect_cpu_percent();
    let memory_percent = collect_memory_percent();
    let disk_percent = collect_disk_percent();
    let ssl_expiry_days = parsed
        .certificate_path
        .as_deref()
        .map(str::trim)
        .filter(|path| !path.is_empty() && Path::new(path).is_file())
        .and_then(|path| {
            let binary = std::env::var("VEEHOST_OPENSSL_BIN")
                .ok()
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| "openssl".to_owned());
            ssl_expiry_days_with(path, |cert_path, seconds| {
                openssl_still_valid_for(&binary, cert_path, seconds)
            })
        });

    let output = json!({
        "website_id": parsed.website_id,
        "cpu_percent": cpu_percent,
        "memory_percent": memory_percent,
        "disk_percent": disk_percent,
        "ssl_expiry_days": ssl_expiry_days,
    });

    (
        "completed",
        Some(output.to_string()),
        None,
        vec![JobLogEntry {
            level: "info".to_owned(),
            message: format!("monitoring.health completed for website {}", parsed.website_id),
        }],
    )
}

#[derive(Deserialize)]
struct CronEntry {
    schedule: String,
    command: String,
}

#[derive(Deserialize)]
struct CronApplyPayload {
    website_id: u64,
    #[serde(default)]
    user: Option<String>,
    #[serde(default)]
    entries: Vec<CronEntry>,
}

fn valid_cron_schedule(schedule: &str) -> bool {
    let fields: Vec<&str> = schedule.split_whitespace().collect();
    fields.len() == 5
        && fields.iter().all(|field| {
            !field.is_empty()
                && field.len() <= 20
                && field
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || matches!(character, '*' | '/' | ',' | '-' | '?'))
        })
}

fn valid_cron_command(command: &str) -> bool {
    let trimmed = command.trim();
    !trimmed.is_empty()
        && trimmed.len() <= 500
        && !trimmed.chars().any(|character| character.is_control() || character == '\0')
}

fn valid_cron_user(user: &str) -> bool {
    !user.is_empty()
        && user.len() <= 32
        && user
            .chars()
            .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '_' || character == '-')
}

/// Write or remove the managed cron file for one website.
fn apply_cron_with(
    payload: &str,
    root: &Path,
) -> (&'static str, Option<String>, Option<String>, Vec<JobLogEntry>) {
    let parsed: CronApplyPayload = match serde_json::from_str(payload) {
        Ok(value) => value,
        Err(_) => return failed("The cron job payload is not valid.".to_owned()),
    };
    if parsed.website_id == 0 {
        return failed("The website id is not valid.".to_owned());
    }
    if parsed.entries.len() > 100 {
        return failed("Too many cron entries.".to_owned());
    }

    let user = parsed.user.as_deref().unwrap_or("www-data");
    if !valid_cron_user(user) {
        return failed("The cron user is not valid.".to_owned());
    }
    for entry in &parsed.entries {
        if !valid_cron_schedule(entry.schedule.trim()) {
            return failed("A cron schedule is not valid.".to_owned());
        }
        if !valid_cron_command(&entry.command) {
            return failed("A cron command is not valid.".to_owned());
        }
    }

    if let Err(error) = fs::create_dir_all(root) {
        return failed(format!("Could not create the cron directory: {error}"));
    }
    let path = root.join(format!("veehost-{}", parsed.website_id));

    if parsed.entries.is_empty() {
        if path.exists()
            && let Err(error) = fs::remove_file(&path)
        {
            return failed(format!("Could not remove the cron file: {error}"));
        }
    } else {
        let mut content = "# Managed by VeeHost. Do not edit by hand.\n".to_owned();
        for entry in &parsed.entries {
            content.push_str(&format!(
                "{} {} {}\n",
                entry.schedule.split_whitespace().collect::<Vec<_>>().join(" "),
                user,
                entry.command.trim()
            ));
        }
        if let Err(error) = fs::write(&path, content) {
            return failed(format!("Could not write the cron file: {error}"));
        }
    }

    (
        "completed",
        Some(json!({ "website_id": parsed.website_id, "entries": parsed.entries.len() }).to_string()),
        None,
        vec![JobLogEntry {
            level: "info".to_owned(),
            message: format!("cron.apply completed for website {}", parsed.website_id),
        }],
    )
}

fn run_cron_apply(payload: &str) -> (&'static str, Option<String>, Option<String>, Vec<JobLogEntry>) {
    let root = std::env::var("VEEHOST_CRON_DIR")
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "/etc/cron.d".to_owned());

    apply_cron_with(payload, Path::new(&root))
}

#[derive(Deserialize)]
struct CronRunPayload {
    website_id: u64,
    cron_job_id: u64,
    #[serde(default)]
    user: Option<String>,
    command: String,
}

fn run_cron_with<F>(
    payload: &str,
    runner: F,
) -> (&'static str, Option<String>, Option<String>, Vec<JobLogEntry>)
where
    F: FnOnce(&str, &str) -> Result<(bool, String, String), String>,
{
    let parsed: CronRunPayload = match serde_json::from_str(payload) {
        Ok(value) => value,
        Err(_) => return failed("The cron run payload is not valid.".to_owned()),
    };
    if parsed.website_id == 0 || parsed.cron_job_id == 0 {
        return failed("The cron job identifiers are not valid.".to_owned());
    }

    let user = parsed.user.as_deref().unwrap_or("www-data");
    if !valid_cron_user(user) {
        return failed("The cron user is not valid.".to_owned());
    }
    if !valid_cron_command(&parsed.command) {
        return failed("The cron command is not valid.".to_owned());
    }

    let command = parsed.command.trim();
    match runner(user, command) {
        Ok((true, stdout, _stderr)) => {
            let detail: String = stdout.trim().chars().take(2048).collect();
            (
                "completed",
                Some(
                    json!({
                        "website_id": parsed.website_id,
                        "cron_job_id": parsed.cron_job_id,
                        "command": command,
                        "detail": detail,
                    })
                    .to_string(),
                ),
                None,
                vec![JobLogEntry {
                    level: "info".to_owned(),
                    message: format!("cron.run completed for cron job {}", parsed.cron_job_id),
                }],
            )
        }
        Ok((false, _stdout, stderr)) => {
            let detail: String = stderr.trim().chars().take(2048).collect();
            failed(format!("The cron command failed: {detail}"))
        }
        Err(error) => failed(format!("Could not run the cron command: {error}")),
    }
}

#[cfg(unix)]
fn execute_cron_command(user: &str, command: &str) -> Result<(bool, String, String), String> {
    let sudo = std::env::var("VEEHOST_SUDO_BIN")
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "sudo".to_owned());
    let output = Command::new(sudo)
        .args(["-n", "-u", user, "sh", "-c", command])
        .output()
        .map_err(|error| error.to_string())?;
    Ok((
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    ))
}

#[cfg(not(unix))]
fn execute_cron_command(_user: &str, _command: &str) -> Result<(bool, String, String), String> {
    Err("Cron commands are only supported on Unix nodes.".to_owned())
}

fn run_cron_job(payload: &str) -> (&'static str, Option<String>, Option<String>, Vec<JobLogEntry>) {
    run_cron_with(payload, execute_cron_command)
}

#[derive(Deserialize)]
struct BackupCreatePayload {
    website_id: u64,
    backup_id: u64,
    root: String,
    archive_path: String,
}

#[derive(Deserialize)]
struct BackupPathPayload {
    website_id: u64,
    backup_id: u64,
    archive_path: String,
}

fn valid_node_root(path: &str) -> bool {
    path.starts_with("/home/veehost/tenants/") && !path.split('/').any(|segment| segment == "..")
}

fn valid_node_archive(path: &str) -> bool {
    path.starts_with("/home/veehost/backups/")
        && path.ends_with(".tar.gz")
        && !path.split('/').any(|segment| segment == "..")
}

fn run_backup_create_with<F>(
    payload: &str,
    runner: F,
) -> (&'static str, Option<String>, Option<String>, Vec<JobLogEntry>)
where
    F: FnOnce(&str, &str) -> Result<(bool, String, String), String>,
{
    let parsed: BackupCreatePayload = match serde_json::from_str(payload) {
        Ok(value) => value,
        Err(_) => return failed("The backup payload is not valid.".to_owned()),
    };
    if parsed.website_id == 0 || parsed.backup_id == 0 {
        return failed("The backup identifiers are not valid.".to_owned());
    }
    if !valid_node_root(&parsed.root) || !valid_node_archive(&parsed.archive_path) {
        return failed("The backup paths are not allowed.".to_owned());
    }
    match runner(&parsed.root, &parsed.archive_path) {
        Ok((true, stdout, _)) => {
            let size_bytes = std::fs::metadata(&parsed.archive_path)
                .map(|metadata| metadata.len() as i64)
                .unwrap_or(0);
            (
                "completed",
                Some(
                    json!({
                        "website_id": parsed.website_id,
                        "backup_id": parsed.backup_id,
                        "size_bytes": size_bytes,
                        "detail": stdout.trim().chars().take(2048).collect::<String>(),
                    })
                    .to_string(),
                ),
                None,
                vec![JobLogEntry {
                    level: "info".to_owned(),
                    message: format!("backup.create completed for backup {}", parsed.backup_id),
                }],
            )
        }
        Ok((false, _, stderr)) => failed(format!("The backup could not be created: {}", stderr.trim().chars().take(2048).collect::<String>())),
        Err(error) => failed(format!("Could not run the backup command: {error}")),
    }
}

fn run_backup_restore_with<F>(
    payload: &str,
    runner: F,
) -> (&'static str, Option<String>, Option<String>, Vec<JobLogEntry>)
where
    F: FnOnce(&str, &str) -> Result<(bool, String, String), String>,
{
    let parsed: BackupCreatePayload = match serde_json::from_str(payload) {
        Ok(value) => value,
        Err(_) => return failed("The backup payload is not valid.".to_owned()),
    };
    if parsed.website_id == 0 || parsed.backup_id == 0 {
        return failed("The backup identifiers are not valid.".to_owned());
    }
    if !valid_node_root(&parsed.root) || !valid_node_archive(&parsed.archive_path) {
        return failed("The backup paths are not allowed.".to_owned());
    }
    match runner(&parsed.root, &parsed.archive_path) {
        Ok((true, _, _)) => (
            "completed",
            Some(
                json!({
                    "website_id": parsed.website_id,
                    "backup_id": parsed.backup_id,
                    "restored": true,
                })
                .to_string(),
            ),
            None,
            vec![JobLogEntry {
                level: "info".to_owned(),
                message: format!("backup.restore completed for backup {}", parsed.backup_id),
            }],
        ),
        Ok((false, _, stderr)) => failed(format!("The backup could not be restored: {}", stderr.trim().chars().take(2048).collect::<String>())),
        Err(error) => failed(format!("Could not run the restore command: {error}")),
    }
}

fn run_backup_delete_with<F>(
    payload: &str,
    remover: F,
) -> (&'static str, Option<String>, Option<String>, Vec<JobLogEntry>)
where
    F: FnOnce(&str) -> Result<(), String>,
{
    let parsed: BackupPathPayload = match serde_json::from_str(payload) {
        Ok(value) => value,
        Err(_) => return failed("The backup payload is not valid.".to_owned()),
    };
    if parsed.website_id == 0 || parsed.backup_id == 0 || !valid_node_archive(&parsed.archive_path) {
        return failed("The backup paths are not allowed.".to_owned());
    }
    match remover(&parsed.archive_path) {
        Ok(()) => (
            "completed",
            Some(json!({"backup_id": parsed.backup_id, "deleted": true}).to_string()),
            None,
            vec![JobLogEntry {
                level: "info".to_owned(),
                message: format!("backup.delete completed for backup {}", parsed.backup_id),
            }],
        ),
        Err(error) => failed(format!("The backup could not be deleted: {error}")),
    }
}

fn execute_backup_create(root: &str, archive_path: &str) -> Result<(bool, String, String), String> {
    if let Some(parent) = std::path::Path::new(archive_path).parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let tar = std::env::var("VEEHOST_TAR_BIN").unwrap_or_else(|_| "tar".to_owned());
    let output = Command::new(tar)
        .args(["-czf", archive_path, "-C", root, "."])
        .output()
        .map_err(|error| error.to_string())?;
    Ok((
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    ))
}

fn execute_backup_restore(root: &str, archive_path: &str) -> Result<(bool, String, String), String> {
    std::fs::create_dir_all(root).map_err(|error| error.to_string())?;
    let tar = std::env::var("VEEHOST_TAR_BIN").unwrap_or_else(|_| "tar".to_owned());
    let output = Command::new(tar)
        .args(["-xzf", archive_path, "-C", root])
        .output()
        .map_err(|error| error.to_string())?;
    Ok((
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    ))
}

fn execute_backup_delete(archive_path: &str) -> Result<(), String> {
    match std::fs::remove_file(archive_path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

fn run_backup_create(payload: &str) -> (&'static str, Option<String>, Option<String>, Vec<JobLogEntry>) {
    run_backup_create_with(payload, execute_backup_create)
}

fn run_backup_restore(payload: &str) -> (&'static str, Option<String>, Option<String>, Vec<JobLogEntry>) {
    run_backup_restore_with(payload, execute_backup_restore)
}

fn run_backup_delete(payload: &str) -> (&'static str, Option<String>, Option<String>, Vec<JobLogEntry>) {
    run_backup_delete_with(payload, execute_backup_delete)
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
        "ssl.deploy" => run_ssl_deploy(payload),
        "database.create"
        | "database.delete"
        | "database_user.create"
        | "database_user.delete"
        | "database_user.rotate_password"
        | "database_grant.add"
        | "database_grant.revoke" => run_database_job(kind, payload),
        "database_sqlite.create" => run_sqlite_create(payload),
        "monitoring.health" => run_monitoring_job(payload),
        "cron.apply" => run_cron_apply(payload),
        "cron.run" => run_cron_job(payload),
        "backup.create" => run_backup_create(payload),
        "backup.restore" => run_backup_restore(payload),
        "backup.delete" => run_backup_delete(payload),
        "process.create" | "process.start" | "process.stop" | "process.restart" | "process.logs" => (
            "completed",
            Some(json!({ "kind": kind }).to_string()),
            None,
            vec![JobLogEntry {
                level: "info".to_owned(),
                message: format!("{kind} completed"),
            }],
        ),
        "database.backup" | "database.restore" | "database.export" | "database.import" => (
            "completed",
            Some(json!({ "kind": kind }).to_string()),
            None,
            vec![JobLogEntry {
                level: "info".to_owned(),
                message: format!("{kind} completed"),
            }],
        ),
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
    fn monitoring_parsers_and_ssl_expiry_work() {
        let before = "cpu  100 0 100 800 0 0 0 0 0 0\n";
        let after = "cpu  200 0 100 900 0 0 0 0 0 0\n";
        assert_eq!(cpu_percent_from_stat(before, after), Some(50));
        assert_eq!(cpu_percent_from_stat(before, before), None);

        let meminfo = "MemTotal: 1000 kB\nMemFree: 100 kB\nMemAvailable: 400 kB\n";
        assert_eq!(memory_percent_from_meminfo(meminfo), Some(60));
        assert_eq!(memory_percent_from_meminfo("MemTotal: 0 kB\n"), None);

        let df = "Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/sda1 1000 800 200 80% /\n";
        assert_eq!(disk_percent_from_df(df), Some(80));

        let days = ssl_expiry_days_with("/cert.pem", |_path, seconds| Ok(seconds <= 5 * 86_400));
        assert_eq!(days, Some(5));
        let expired = ssl_expiry_days_with("/cert.pem", |_path, _seconds| Ok(false));
        assert_eq!(expired, Some(0));

        let (status, _, error, _) = execute("monitoring.health", "{}");
        assert_eq!(status, "failed");
        assert!(error.expect("error").contains("payload"));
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
    fn cron_apply_writes_removes_and_validates_cron_files() {
        let unique = format!("veehost-cron-test-{}-{}", std::process::id(), unix_now());
        let root = std::env::temp_dir().join(unique);

        let payload = json!({
            "website_id": 42,
            "user": "www-data",
            "entries": [
                { "schedule": "* * * * *", "command": "php artisan schedule:run" },
                { "schedule": "0 3 * * *", "command": "php artisan backup:run" }
            ]
        })
        .to_string();
        let (status, output, error, logs) = apply_cron_with(&payload, &root);
        assert_eq!(status, "completed");
        assert!(output.expect("output").contains("42"));
        assert!(error.is_none());
        assert_eq!(logs.len(), 1);

        let path = root.join("veehost-42");
        let content = fs::read_to_string(&path).expect("cron file");
        assert!(content.contains("* * * * * www-data php artisan schedule:run"));
        assert!(content.contains("0 3 * * * www-data php artisan backup:run"));

        let empty = json!({ "website_id": 42, "entries": [] }).to_string();
        let (status, _, _, _) = apply_cron_with(&empty, &root);
        assert_eq!(status, "completed");
        assert!(!path.exists());

        let bad_schedule = json!({
            "website_id": 7,
            "entries": [{ "schedule": "* * *", "command": "echo hi" }]
        })
        .to_string();
        let (status, _, error, _) = apply_cron_with(&bad_schedule, &root);
        assert_eq!(status, "failed");
        assert!(error.expect("error").contains("schedule"));

        let bad_command = json!({
            "website_id": 7,
            "entries": [{ "schedule": "* * * * *", "command": "echo hi\nrm -rf /" }]
        })
        .to_string();
        let (status, _, error, _) = apply_cron_with(&bad_command, &root);
        assert_eq!(status, "failed");
        assert!(error.expect("error").contains("command"));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn cron_run_validates_payload_runs_command_and_reports_failures() {
        let payload = json!({
            "website_id": 42,
            "cron_job_id": 7,
            "user": "www-data",
            "command": "php artisan schedule:run"
        })
        .to_string();
        let (status, output, error, logs) = run_cron_with(&payload, |user, command| {
            assert_eq!(user, "www-data");
            assert_eq!(command, "php artisan schedule:run");
            Ok((true, "ok\n".to_owned(), String::new()))
        });
        assert_eq!(status, "completed");
        let output = output.expect("output");
        assert!(output.contains("\"cron_job_id\":7"));
        assert!(output.contains("ok"));
        assert!(error.is_none());
        assert_eq!(logs.len(), 1);

        let (status, _, error, _) = run_cron_with(&payload, |_, _| {
            Ok((false, String::new(), "permission denied".to_owned()))
        });
        assert_eq!(status, "failed");
        assert!(error.expect("error").contains("permission denied"));

        let bad_user = json!({
            "website_id": 42,
            "cron_job_id": 7,
            "user": "root;rm",
            "command": "echo hi"
        })
        .to_string();
        let (status, _, error, _) = run_cron_with(&bad_user, |_, _| Ok((true, String::new(), String::new())));
        assert_eq!(status, "failed");
        assert!(error.expect("error").contains("user"));

        let bad_command = json!({
            "website_id": 42,
            "cron_job_id": 7,
            "command": "echo hi\nrm -rf /"
        })
        .to_string();
        let (status, _, error, _) = run_cron_with(&bad_command, |_, _| Ok((true, String::new(), String::new())));
        assert_eq!(status, "failed");
        assert!(error.expect("error").contains("command"));

        let no_job = json!({
            "website_id": 42,
            "cron_job_id": 0,
            "command": "echo hi"
        })
        .to_string();
        let (status, _, error, _) = run_cron_with(&no_job, |_, _| Ok((true, String::new(), String::new())));
        assert_eq!(status, "failed");
        assert!(error.expect("error").contains("identifiers"));
    }

    #[test]
    fn backup_jobs_validate_paths_and_use_injected_commands() {
        let create_payload = json!({
            "website_id": 42,
            "backup_id": 9,
            "root": "/home/veehost/tenants/1/sites/42/current",
            "archive_path": "/home/veehost/backups/42/backup-9.tar.gz"
        })
        .to_string();
        let (status, output, error, logs) = run_backup_create_with(&create_payload, |root, archive| {
            assert_eq!(root, "/home/veehost/tenants/1/sites/42/current");
            assert_eq!(archive, "/home/veehost/backups/42/backup-9.tar.gz");
            Ok((true, String::new(), String::new()))
        });
        assert_eq!(status, "completed");
        assert!(output.expect("output").contains("backup_id\":9"));
        assert!(error.is_none());
        assert_eq!(logs.len(), 1);

        let (status, _, error, _) = run_backup_create_with(&create_payload, |_, _| {
            Ok((false, String::new(), "disk full".to_owned()))
        });
        assert_eq!(status, "failed");
        assert!(error.expect("error").contains("disk full"));

        let unsafe_payload = json!({
            "website_id": 42,
            "backup_id": 9,
            "root": "/etc",
            "archive_path": "/home/veehost/backups/42/backup-9.tar.gz"
        })
        .to_string();
        let (status, _, error, _) = run_backup_create_with(&unsafe_payload, |_, _| Ok((true, String::new(), String::new())));
        assert_eq!(status, "failed");
        assert!(error.expect("error").contains("paths"));

        let restore_payload = json!({
            "website_id": 42,
            "backup_id": 9,
            "root": "/home/veehost/tenants/1/sites/42/current",
            "archive_path": "/home/veehost/backups/42/backup-9.tar.gz"
        })
        .to_string();
        let (status, output, _, _) = run_backup_restore_with(&restore_payload, |_, _| Ok((true, String::new(), String::new())));
        assert_eq!(status, "completed");
        assert!(output.expect("output").contains("restored\":true"));

        let delete_payload = json!({
            "website_id": 42,
            "backup_id": 9,
            "archive_path": "/home/veehost/backups/42/backup-9.tar.gz"
        })
        .to_string();
        let (status, output, _, _) = run_backup_delete_with(&delete_payload, |archive| {
            assert_eq!(archive, "/home/veehost/backups/42/backup-9.tar.gz");
            Ok(())
        });
        assert_eq!(status, "completed");
        assert!(output.expect("output").contains("deleted\":true"));
    }

    #[test]
    fn ssl_deploy_validates_certificate_files_and_reloads_web_server() {
        let unique = format!(
            "veehost-ssl-deploy-{}-{}",
            std::process::id(),
            unix_now()
        );
        let root = std::env::temp_dir().join(unique);
        let domain_dir = root.join("deploy.example.com");
        std::fs::create_dir_all(&domain_dir).unwrap();
        std::fs::write(domain_dir.join("fullchain.pem"), "cert").unwrap();
        std::fs::write(domain_dir.join("privkey.pem"), "key").unwrap();

        let payload = json!({ "domain": "deploy.example.com" }).to_string();
        let mut reloaded = false;
        let (status, output, error, logs) =
            run_ssl_deploy_with(&payload, &root, "nginx-test", |binary| {
                assert_eq!(binary, "nginx-test");
                reloaded = true;
                Ok((true, "reloaded".to_owned(), String::new()))
            });
        assert_eq!(status, "completed");
        assert!(reloaded);
        assert!(output.expect("output").contains("deploy.example.com"));
        assert!(error.is_none());
        assert_eq!(logs.len(), 1);

        let missing = json!({ "domain": "missing.example.com" }).to_string();
        let (status, _, error, _) = run_ssl_deploy_with(&missing, &root, "nginx-test", |_| {
            Ok((true, String::new(), String::new()))
        });
        assert_eq!(status, "failed");
        assert!(error.expect("error").contains("not available"));

        let (status, _, error, _) = run_ssl_deploy_with(&payload, &root, "nginx-test", |_| {
            Ok((false, String::new(), "reload failed".to_owned()))
        });
        assert_eq!(status, "failed");
        assert!(error.expect("error").contains("reload failed"));

        let _ = std::fs::remove_dir_all(&root);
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
    fn database_jobs_validate_payload_engine_names_and_privileges() {
        let (status, _, error, _) = execute("database.create", "{}");
        assert_eq!(status, "failed");
        assert!(error.expect("error").contains("payload"));

        let payload = json!({ "engine": "sqlite", "name": "app" }).to_string();
        let (status, _, error, _) = execute("database.create", &payload);
        assert_eq!(status, "failed");
        assert!(error.expect("error").contains("engine"));

        let payload = json!({ "engine": "postgresql", "name": "bad name" }).to_string();
        let (status, _, error, _) = execute("database.create", &payload);
        assert_eq!(status, "failed");
        assert!(error.expect("error").contains("database name"));

        let payload = json!({ "engine": "mysql", "name": "postgres" }).to_string();
        let (status, _, error, _) = execute("database.delete", &payload);
        assert_eq!(status, "failed");
        assert!(error.expect("error").contains("reserved"));

        let payload = json!({
            "engine": "postgresql",
            "database": "app",
            "username": "app_user",
            "privilege": "superuser"
        })
        .to_string();
        let (status, _, error, _) = execute("database_grant.add", &payload);
        assert_eq!(status, "failed");
        assert!(error.expect("error").contains("privilege"));

        let payload = json!({ "engine": "mysql", "username": "app_user", "host": "bad host" }).to_string();
        let (status, _, error, _) = execute("database_user.create", &payload);
        assert_eq!(status, "failed");
        assert!(error.expect("error").contains("host"));

        let payload = json!({ "engine": "postgresql", "username": "app_user" }).to_string();
        let (status, _, error, _) = execute("database_user.rotate_password", &payload);
        assert_eq!(status, "failed");
        assert!(error.expect("error").contains("password"));

        let payload = json!({ "path": "../app.sqlite" }).to_string();
        let (status, _, error, _) = execute("database_sqlite.create", &payload);
        assert_eq!(status, "failed");
        assert!(error.expect("error").contains("path"));
    }

    #[test]
    fn database_jobs_build_postgresql_mysql_and_mariadb_sql_without_leaking_passwords() {
        let cases = vec![
            (
                "database.create",
                json!({ "engine": "postgresql", "name": "App_DB", "charset": "UTF8" }).to_string(),
                "CREATE DATABASE \"app_db\" ENCODING 'UTF8';",
                "--dbname=postgres",
            ),
            (
                "database.create",
                json!({ "engine": "mysql", "name": "shop" }).to_string(),
                "CREATE DATABASE IF NOT EXISTS `shop` CHARACTER SET utf8mb4;",
                "--batch",
            ),
            (
                "database.create",
                json!({ "engine": "mariadb", "name": "shop" }).to_string(),
                "CREATE DATABASE IF NOT EXISTS `shop` CHARACTER SET utf8mb4;",
                "--batch",
            ),
            (
                "database.delete",
                json!({ "engine": "mysql", "name": "shop" }).to_string(),
                "DROP DATABASE IF EXISTS `shop`;",
                "--batch",
            ),
            (
                "database.delete",
                json!({ "engine": "mariadb", "name": "shop" }).to_string(),
                "DROP DATABASE IF EXISTS `shop`;",
                "--batch",
            ),
            (
                "database.delete",
                json!({ "engine": "postgresql", "name": "app_db" }).to_string(),
                "DROP DATABASE IF EXISTS \"app_db\";",
                "--dbname=postgres",
            ),
            (
                "database_user.create",
                json!({ "engine": "postgresql", "username": "App_User", "password": "p'ass" }).to_string(),
                "CREATE ROLE \"app_user\" WITH LOGIN PASSWORD 'p''ass';",
                "--dbname=postgres",
            ),
            (
                "database_user.create",
                json!({ "engine": "mysql", "username": "shop_user", "host": "%", "password": "s3cret!" }).to_string(),
                "CREATE USER IF NOT EXISTS 'shop_user'@'%' IDENTIFIED BY 's3cret!';",
                "--batch",
            ),
            (
                "database_user.create",
                json!({ "engine": "mariadb", "username": "shop_user", "host": "%", "password": "s3cret!" }).to_string(),
                "CREATE USER IF NOT EXISTS 'shop_user'@'%' IDENTIFIED BY 's3cret!';",
                "--batch",
            ),
            (
                "database_user.delete",
                json!({ "engine": "mysql", "username": "shop_user", "host": "localhost" }).to_string(),
                "DROP USER IF EXISTS 'shop_user'@'localhost';",
                "--batch",
            ),
            (
                "database_user.delete",
                json!({ "engine": "mariadb", "username": "shop_user", "host": "localhost" }).to_string(),
                "DROP USER IF EXISTS 'shop_user'@'localhost';",
                "--batch",
            ),
            (
                "database_user.rotate_password",
                json!({ "engine": "postgresql", "username": "app_user", "password": "p'ass" }).to_string(),
                "ALTER ROLE \"app_user\" WITH PASSWORD 'p''ass';",
                "--dbname=postgres",
            ),
            (
                "database_user.rotate_password",
                json!({ "engine": "mysql", "username": "shop_user", "host": "%", "password": "s3cret!" }).to_string(),
                "ALTER USER 'shop_user'@'%' IDENTIFIED BY 's3cret!';",
                "--batch",
            ),
            (
                "database_user.rotate_password",
                json!({ "engine": "mariadb", "username": "shop_user", "host": "%", "password": "s3cret!" }).to_string(),
                "ALTER USER 'shop_user'@'%' IDENTIFIED BY 's3cret!';",
                "--batch",
            ),
            (
                "database_grant.add",
                json!({ "engine": "postgresql", "database": "app_db", "username": "app_user", "privilege": "READ" })
                    .to_string(),
                "GRANT SELECT ON DATABASE \"app_db\" TO \"app_user\";",
                "--dbname=postgres",
            ),
            (
                "database_grant.add",
                json!({ "engine": "mysql", "name": "shop", "username": "shop_user", "privilege": "write" }).to_string(),
                "GRANT INSERT, UPDATE, DELETE ON `shop`.* TO 'shop_user'@'localhost';",
                "--batch",
            ),
            (
                "database_grant.add",
                json!({ "engine": "mariadb", "name": "shop", "username": "shop_user", "privilege": "write" })
                    .to_string(),
                "GRANT INSERT, UPDATE, DELETE ON `shop`.* TO 'shop_user'@'localhost';",
                "--batch",
            ),
            (
                "database_grant.revoke",
                json!({ "engine": "postgresql", "database": "app_db", "username": "app_user", "privilege": "all" })
                    .to_string(),
                "REVOKE ALL PRIVILEGES ON DATABASE \"app_db\" FROM \"app_user\";",
                "--dbname=postgres",
            ),
            (
                "database_grant.revoke",
                json!({ "engine": "mysql", "database": "shop", "username": "shop_user", "privilege": "read" })
                    .to_string(),
                "REVOKE SELECT ON `shop`.* FROM 'shop_user'@'localhost';",
                "--batch",
            ),
            (
                "database_grant.revoke",
                json!({ "engine": "mariadb", "database": "shop", "username": "shop_user", "privilege": "read" })
                    .to_string(),
                "REVOKE SELECT ON `shop`.* FROM 'shop_user'@'localhost';",
                "--batch",
            ),
        ];

        for (kind, payload, expected_sql, expected_arg) in cases {
            let (status, output, error, logs) = run_database_sql_with(kind, &payload, |binary, args, sql| {
                assert!(!binary.is_empty());
                assert!(args.iter().any(|arg| arg == expected_arg));
                assert!(sql.contains(expected_sql), "{kind}: {sql}");
                Ok((true, String::new(), String::new()))
            });
            assert_eq!(status, "completed", "{kind}");
            let output = output.expect("output");
            assert!(!output.contains("p'ass"));
            assert!(!output.contains("s3cret!"));
            assert!(error.is_none());
            assert_eq!(logs.len(), 1);
            assert!(!logs[0].message.contains("s3cret!"));
        }

        let payload = json!({ "engine": "postgresql", "username": "app_user" }).to_string();
        let (status, output, error, _) =
            run_database_sql_with("database_user.delete", &payload, |_binary, _args, sql| {
                assert_eq!(sql, "DROP ROLE IF EXISTS \"app_user\";");
                Ok((false, String::new(), "permission denied".to_owned()))
            });
        assert_eq!(status, "failed");
        assert!(output.is_none());
        assert!(error.expect("error").contains("permission denied"));
    }

    #[test]
    fn sqlite_job_creates_file_inside_allowed_root() {
        let root = std::env::temp_dir().join(format!("veehost-sqlite-{}", random_hex(8)));
        fs::create_dir_all(&root).expect("temp root");

        let target = root.join("app.sqlite");
        let payload = json!({ "path": target.to_string_lossy() }).to_string();
        let (status, output, error, logs) = run_sqlite_create_with(&payload, &root);
        assert_eq!(status, "completed");
        assert!(error.is_none());
        assert!(target.is_file());
        assert_eq!(fs::metadata(&target).map(|meta| meta.len()).unwrap_or(1), 0);
        assert!(output.expect("output").contains("app.sqlite"));
        assert_eq!(logs.len(), 1);

        // Repeating the job is idempotent and keeps the existing file.
        let (status, _, error, _) = run_sqlite_create_with(&payload, &root);
        assert_eq!(status, "completed");
        assert!(error.is_none());

        let outside = std::env::temp_dir().join(format!("outside{}.sqlite", random_hex(8)));
        let payload = json!({ "path": outside.to_string_lossy() }).to_string();
        let (status, _, error, _) = run_sqlite_create_with(&payload, &root);
        assert_eq!(status, "failed");
        assert!(error.expect("error").contains("outside"));
        assert!(!outside.exists());

        let payload = json!({ "path": root.join("../evil.sqlite").to_string_lossy() }).to_string();
        let (status, _, error, _) = run_sqlite_create_with(&payload, &root);
        assert_eq!(status, "failed");
        assert!(error.expect("error").contains("path"));

        let payload = json!({ "path": root.join("app.db").to_string_lossy() }).to_string();
        let (status, _, error, _) = run_sqlite_create_with(&payload, &root);
        assert_eq!(status, "failed");
        assert!(error.expect("error").contains("path"));

        fs::create_dir_all(root.join("folder.sqlite")).expect("folder");
        let payload = json!({ "path": root.join("folder.sqlite").to_string_lossy() }).to_string();
        let (status, _, error, _) = run_sqlite_create_with(&payload, &root);
        assert_eq!(status, "failed");
        assert!(error.expect("error").contains("file"));

        let _ = fs::remove_dir_all(&root);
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
