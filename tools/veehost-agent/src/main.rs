//! VeeHost node agent: sends heartbeats to the control plane, claims pending node jobs and reports results.

use std::process::ExitCode;
use std::time::Duration;

use serde_json::{Value, json};

const HELP: &str = "\
veehost-agent - VeeHost node agent

Usage:
  veehost-agent --server <url> --node <name> --token <token> [--interval <seconds>] [--once]

Options:
  --server <url>       Base URL of the control plane, for example https://panel.example.com
  --node <name>        Node name created with `veehost:register-node`
  --token <token>      Agent token printed by `veehost:register-node`
  --interval <seconds> Seconds between cycles (default 30)
  --once               Run one heartbeat and job cycle, then exit
  -h, --help           Show this help
  --version            Print the agent version";

struct Config {
    server: String,
    node: String,
    token: String,
    interval: u64,
    once: bool,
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

    loop {
        match cycle(&config) {
            Ok(reported) => {
                println!("node {} heartbeat ok, jobs reported: {reported}", config.node);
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
    let mut interval = 30_u64;
    let mut once = false;
    let mut args = args.into_iter();

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--version" => {
                println!("veehost-agent {}", env!("CARGO_PKG_VERSION"));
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
        token: token.ok_or_else(|| "--token is required".to_owned())?,
        interval,
        once,
    }))
}

fn endpoint(server: &str, path: &str) -> String {
    format!("{}/{}", server.trim_end_matches('/'), path.trim_start_matches('/'))
}

fn post(config: &Config, path: &str, body: Value) -> Result<Value, String> {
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

fn cycle(config: &Config) -> Result<usize, String> {
    post(
        config,
        "/api/node/heartbeat",
        json!({ "node": config.node, "token": config.token }),
    )?;

    let mut reported = 0;

    while let Some(job) = claim(config)? {
        let id = job["id"].as_u64().ok_or("claimed job has no id")?;
        let kind = job["kind"].as_str().unwrap_or_default();
        let payload = job["payload"].as_str().unwrap_or("{}");
        let (status, output) = execute(kind, payload);

        post(
            config,
            "/api/node/jobs/complete",
            json!({
                "node": config.node,
                "token": config.token,
                "job_id": id,
                "status": status,
                "output": output,
            }),
        )?;

        reported += 1;
    }

    Ok(reported)
}

fn claim(config: &Config) -> Result<Option<Value>, String> {
    let response = post(
        config,
        "/api/node/jobs/claim",
        json!({ "node": config.node, "token": config.token }),
    )?;

    Ok(response.get("job").filter(|job| !job.is_null()).cloned())
}

/// Run one job. Only listed job kinds are allowed; anything else is reported as failed.
fn execute(kind: &str, _payload: &str) -> (&'static str, String) {
    match kind {
        "noop.ping" => ("completed", json!({ "pong": true }).to_string()),
        other => (
            "failed",
            json!({ "error": format!("Unsupported job kind: {other}") }).to_string(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> Config {
        Config {
            server: "https://panel.example.com/".to_owned(),
            node: "node-1".to_owned(),
            token: "token".to_owned(),
            interval: 30,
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
    fn parses_required_arguments() {
        let parsed = parse_args([
            "--server".to_owned(),
            "http://127.0.0.1:8000".to_owned(),
            "--node".to_owned(),
            "node-1".to_owned(),
            "--token".to_owned(),
            "abc".to_owned(),
            "--once".to_owned(),
        ])
        .expect("arguments parse")
        .expect("config is present");

        assert_eq!(parsed.server, "http://127.0.0.1:8000");
        assert_eq!(parsed.node, "node-1");
        assert_eq!(parsed.interval, 30);
        assert!(parsed.once);
        assert!(parse_args(["--node".to_owned(), "node-1".to_owned()]).is_err());
    }

    #[test]
    fn runs_ping_jobs_and_rejects_unknown_kinds() {
        let (status, output) = execute("noop.ping", "{}");
        assert_eq!(status, "completed");
        assert!(output.contains("\"pong\":true") || output.contains("\"pong\": true"));

        let (status, output) = execute("shell.exec", "rm -rf /");
        assert_eq!(status, "failed");
        assert!(output.contains("Unsupported job kind"));
    }

    #[test]
    fn cycle_requires_a_reachable_server() {
        // A server on a closed local port must fail instead of silently succeeding.
        let mut broken = config();
        broken.server = "http://127.0.0.1:9".to_owned();

        assert!(cycle(&broken).is_err());
    }
}
