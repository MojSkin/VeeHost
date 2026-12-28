//! Read-only host inspection. No function in this module writes files, changes services or runs
//! commands other than version probes, `systemctl is-active`, `nginx -T` and `df -Pm`.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::model::{DiscoveryReport, HostInfo, ServiceInfo, WebsiteInfo};
use crate::parsers;

const SCHEMA_VERSION: u32 = 1;

struct ServiceProbe {
    name: &'static str,
    binaries: &'static [&'static str],
    version_args: &'static [&'static str],
    units: &'static [&'static str],
}

const SERVICES: &[ServiceProbe] = &[
    ServiceProbe {
        name: "nginx",
        binaries: &["nginx"],
        version_args: &["-v"],
        units: &["nginx"],
    },
    ServiceProbe {
        name: "php",
        binaries: &["php"],
        version_args: &["-v"],
        units: &[],
    },
    ServiceProbe {
        name: "postgresql",
        binaries: &["psql"],
        version_args: &["--version"],
        units: &["postgresql"],
    },
    ServiceProbe {
        name: "mysql",
        binaries: &["mysql", "mariadb"],
        version_args: &["--version"],
        units: &["mysql", "mariadb"],
    },
    ServiceProbe {
        name: "redis",
        binaries: &["redis-server"],
        version_args: &["--version"],
        units: &["redis-server", "redis"],
    },
    ServiceProbe {
        name: "docker",
        binaries: &["docker"],
        version_args: &["--version"],
        units: &["docker"],
    },
];

/// Run a command and return its combined output when the command could be started.
fn run(binary: &str, args: &[&str]) -> Option<(bool, String)> {
    let output = Command::new(binary).args(args).output().ok()?;
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr);

    if !stderr.trim().is_empty() {
        if !text.is_empty() {
            text.push('\n');
        }

        text.push_str(&stderr);
    }

    Some((output.status.success(), text))
}

fn is_active(units: &[&str]) -> Option<bool> {
    for unit in units {
        if let Some((success, output)) = run("systemctl", &["is-active", unit]) {
            let state = output.trim();

            if success && state == "active" {
                return Some(true);
            }

            if state == "inactive" || state == "failed" {
                return Some(false);
            }
        }
    }

    None
}

fn read_text(path: &str) -> Option<String> {
    fs::read_to_string(path).ok()
}

pub fn collect() -> DiscoveryReport {
    let mut warnings = Vec::new();
    let host = host_info();
    let services = collect_services();
    let websites = collect_websites(&mut warnings);

    DiscoveryReport {
        schema_version: SCHEMA_VERSION,
        host,
        services,
        websites,
        warnings,
    }
}

fn host_info() -> HostInfo {
    let hostname = std::env::var("HOSTNAME")
        .or_else(|_| std::env::var("COMPUTERNAME"))
        .ok()
        .or_else(|| read_text("/proc/sys/kernel/hostname").map(|value| value.trim().to_owned()))
        .unwrap_or_else(|| "unknown".to_owned());

    let os = read_text("/etc/os-release")
        .and_then(|text| parsers::parse_os_pretty_name(&text))
        .unwrap_or_else(|| std::env::consts::OS.to_owned());

    let kernel = read_text("/proc/sys/kernel/osrelease")
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "unknown".to_owned());

    let memory_total_mb = read_text("/proc/meminfo")
        .map(|text| parsers::parse_memory_total_mb(&text))
        .unwrap_or(0);

    let disks = run("df", &["-PTm"])
        .filter(|(success, _)| *success)
        .map(|(_, output)| parsers::parse_df(&output))
        .unwrap_or_default();

    HostInfo {
        hostname,
        os,
        kernel,
        architecture: std::env::consts::ARCH.to_owned(),
        cpu_cores: std::thread::available_parallelism()
            .map(|value| value.get())
            .unwrap_or(0),
        memory_total_mb,
        disks,
    }
}

fn collect_services() -> Vec<ServiceInfo> {
    SERVICES
        .iter()
        .map(|probe| {
            let mut version = None;

            for binary in probe.binaries {
                if let Some((_, output)) = run(binary, probe.version_args) {
                    version = parsers::clean_version(&output);
                    break;
                }
            }

            let installed = version.is_some();
            let active = if installed && !probe.units.is_empty() {
                is_active(probe.units)
            } else {
                None
            };

            ServiceInfo {
                name: probe.name.to_owned(),
                installed,
                version,
                active,
            }
        })
        .collect()
}

fn collect_websites(warnings: &mut Vec<String>) -> Vec<WebsiteInfo> {
    let Some((success, output)) = run("nginx", &["-T"]) else {
        warnings.push("nginx was not found; website discovery was skipped.".to_owned());
        return Vec::new();
    };

    if output.trim().is_empty() {
        warnings.push("nginx -T printed no configuration; website discovery was skipped.".to_owned());
        return Vec::new();
    }

    if !success {
        warnings.push("nginx -T reported errors; parsed the configuration it printed.".to_owned());
    }

    parsers::parse_nginx(&output, &|path| Path::new(path).is_file())
}
