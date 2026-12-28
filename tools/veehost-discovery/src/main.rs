mod collect;
mod model;
mod parsers;

use std::process::ExitCode;

use model::{DiscoveryReport, SiteKind, WebsiteInfo};

const HELP: &str = "\
veehost-discovery - read-only server discovery for VeeHost

Usage:
  veehost-discovery [--json]

Options:
  --json       Print the report as JSON instead of text
  --version    Print the tool version
  -h, --help   Show this help

The tool only reads files and runs read-only probes (version flags, systemctl is-active,
nginx -T, df -PTm). It does not change the server and does not print file contents such as
environment files or private keys.";

fn main() -> ExitCode {
    let mut json = false;

    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--json" => json = true,
            "--version" => {
                println!("veehost-discovery {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            "-h" | "--help" => {
                println!("{HELP}");
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("Unknown option: {other}\n\n{HELP}");
                return ExitCode::from(2);
            }
        }
    }

    let report = collect::collect();

    if json {
        match serde_json::to_string_pretty(&report) {
            Ok(output) => println!("{output}"),
            Err(error) => {
                eprintln!("Could not encode the report: {error}");
                return ExitCode::FAILURE;
            }
        }
    } else {
        print!("{}", render_text(&report));
    }

    ExitCode::SUCCESS
}

fn kind_label(kind: SiteKind) -> &'static str {
    match kind {
        SiteKind::Static => "static",
        SiteKind::Php => "php",
        SiteKind::Laravel => "laravel",
        SiteKind::Process => "process",
        SiteKind::Unknown => "unknown",
    }
}

fn render_website(site: &WebsiteInfo) -> String {
    let names = if site.server_names.is_empty() {
        "(no server name)".to_owned()
    } else {
        site.server_names.join(", ")
    };
    let listens = if site.listens.is_empty() {
        "-".to_owned()
    } else {
        site.listens.join(", ")
    };

    let mut lines = vec![format!("  - {names} [{}] (listen: {listens})", kind_label(site.kind))];

    if let Some(root) = &site.root {
        lines.push(format!("      root: {root}"));
    }

    if let Some(socket) = &site.php_socket {
        lines.push(format!("      php: {socket}"));
    }

    for upstream in &site.upstreams {
        lines.push(format!("      proxy: {upstream}"));
    }

    if let Some(certificate) = &site.certificate {
        lines.push(format!("      certificate: {certificate}"));
    }

    lines.join("\n")
}

fn render_text(report: &DiscoveryReport) -> String {
    let mut out = String::new();
    let host = &report.host;

    out.push_str(&format!("Host: {} ({})\n", host.hostname, host.os));
    out.push_str(&format!(
        "System: kernel {}, {}, {} CPU cores, {} MB memory\n",
        host.kernel, host.architecture, host.cpu_cores, host.memory_total_mb
    ));

    for disk in &host.disks {
        out.push_str(&format!(
            "Disk: {} on {} ({}, {} MB free of {} MB)\n",
            disk.device, disk.mount_point, disk.file_system, disk.available_mb, disk.total_mb
        ));
    }

    out.push_str("\nServices:\n");

    for service in &report.services {
        let state = match service.active {
            Some(true) => "active",
            Some(false) => "inactive",
            None => "unknown",
        };
        let version = service.version.as_deref().unwrap_or("not installed");

        out.push_str(&format!("  - {}: {state}, {version}\n", service.name));
    }

    out.push_str("\nWebsites:\n");

    if report.websites.is_empty() {
        out.push_str("  (none found)\n");
    } else {
        for site in &report.websites {
            out.push_str(&render_website(site));
            out.push('\n');
        }
    }

    if !report.warnings.is_empty() {
        out.push_str("\nWarnings:\n");

        for warning in &report.warnings {
            out.push_str(&format!("  - {warning}\n"));
        }
    }

    out
}
