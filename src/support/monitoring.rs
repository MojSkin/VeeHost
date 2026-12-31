use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};
use veehost_protocol::HeartbeatMetrics;

use crate::models::{Domain, MonitoringAlert, MonitoringMetric, NodeMetric, SslCertificate, Website};
use crate::support::{hosting, notifications};

pub const CPU_WARNING_PERCENT: i32 = 85;
pub const CPU_CRITICAL_PERCENT: i32 = 95;
pub const MEMORY_WARNING_PERCENT: i32 = 85;
pub const MEMORY_CRITICAL_PERCENT: i32 = 95;
pub const DISK_WARNING_PERCENT: i32 = 85;
pub const DISK_CRITICAL_PERCENT: i32 = 95;
pub const SSL_WARNING_DAYS: i32 = 14;
pub const SSL_CRITICAL_DAYS: i32 = 7;

/// Store one node heartbeat sample and evaluate alerts for CPU, memory and disk usage.
pub async fn record_node_metrics(node_id: u64, metrics: &HeartbeatMetrics) -> laravel::Result<()> {
    let now: Timestamp = laravel::now().into();

    create!(NodeMetric {
        node_id,
        cpu_percent: metrics.cpu_percent,
        memory_percent: metrics.memory_percent,
        disk_percent: metrics.disk_percent,
        load_1: metrics.load_1,
        load_5: metrics.load_5,
        load_15: metrics.load_15,
        recorded_at: now,
    })
    .await?;

    let samples = [
        ("cpu_percent", metrics.cpu_percent, CPU_WARNING_PERCENT, CPU_CRITICAL_PERCENT, "CPU usage"),
        (
            "memory_percent",
            metrics.memory_percent,
            MEMORY_WARNING_PERCENT,
            MEMORY_CRITICAL_PERCENT,
            "Memory usage",
        ),
        (
            "disk_percent",
            metrics.disk_percent,
            DISK_WARNING_PERCENT,
            DISK_CRITICAL_PERCENT,
            "Disk usage",
        ),
    ];

    for (metric, value, warning, critical, label) in samples {
        if let Some(value) = value {
            record_metric(Some(node_id), None, metric, value, now).await?;
            evaluate_upper_alert(Some(node_id), None, metric, value, warning, critical, label).await?;
        }
    }

    Ok(())
}

/// Record CPU, memory and disk usage from the website's latest node sample, and SSL expiry days.
pub async fn collect_website_metrics(website: &Website) -> laravel::Result<()> {
    let now: Timestamp = laravel::now().into();

    if let Some(node_id) = website.node_id {
        let latest = NodeMetric::query()
            .filter(NodeMetric::node_id.eq(node_id))
            .order_by(NodeMetric::recorded_at.desc())
            .first()
            .await?;

        if let Some(metric) = latest {
            record_website_usage(
                website.id,
                metric.cpu_percent,
                metric.memory_percent,
                metric.disk_percent,
                now,
            )
            .await?;
        }
    }

    let certificates = SslCertificate::query()
        .filter(SslCertificate::website_id.eq(website.id))
        .get()
        .await?;

    let mut min_days: Option<i32> = None;
    for certificate in certificates {
        if let Some(expires_at) = certificate.expires_at {
            let days = days_until(now, expires_at);
            min_days = Some(match min_days {
                Some(current) => current.min(days),
                None => days,
            });
        }
    }

    if let Some(days) = min_days {
        record_ssl_expiry_days(website.id, days, now).await?;
    }

    Ok(())
}

/// Queue a node health job for a website. Returns false when the website has no node.
pub async fn queue_health_job(website: &Website) -> laravel::Result<bool> {
    if website.node_id.is_none() {
        return Ok(false);
    }

    let domain = Domain::query()
        .filter(Domain::website_id.eq(website.id))
        .order_by(Domain::id.asc())
        .first()
        .await?
        .map(|domain| domain.name)
        .or_else(|| website.primary_domain.clone());
    let certificate_path = domain
        .as_ref()
        .map(|domain| format!("/etc/letsencrypt/live/{domain}/cert.pem"));

    hosting::queue_job(
        website,
        "monitoring.health",
        serde_json::json!({
            "website_id": website.id,
            "domain": domain,
            "certificate_path": certificate_path,
        }),
    )
    .await?;

    Ok(true)
}

/// Collect metrics for websites with nodes through node jobs, and locally for other websites.
pub async fn collect_all_websites() -> laravel::Result<usize> {
    let websites = Website::query().get().await?;
    let mut count = 0;
    for website in &websites {
        if website.node_id.is_some() {
            if queue_health_job(website).await? {
                count += 1;
            }
        } else {
            collect_website_metrics(website).await?;
            count += 1;
        }
    }

    Ok(count)
}

/// Apply a completed or failed `monitoring.health` node job result to website metrics and alerts.
pub async fn apply_job_result(
    kind: &str,
    payload: Option<&str>,
    succeeded: bool,
    retry: bool,
    output: Option<&str>,
) -> laravel::Result<()> {
    if kind != "monitoring.health" {
        return Ok(());
    }

    let Some(website_id) = payload_u64(payload, "website_id") else {
        return Ok(());
    };

    if !succeeded {
        if !retry {
            apply_alert(
                None,
                Some(website_id),
                "health_check",
                0,
                Some(("critical", 0, "Website health check failed.".to_owned())),
            )
            .await?;
        }
        return Ok(());
    }

    let Some(output) = output else {
        return Ok(());
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(output) else {
        return Ok(());
    };

    let now: Timestamp = laravel::now().into();
    let cpu = json_i32(&value, "cpu_percent");
    let memory = json_i32(&value, "memory_percent");
    let disk = json_i32(&value, "disk_percent");
    record_website_usage(website_id, cpu, memory, disk, now).await?;

    if let Some(days) = json_i32(&value, "ssl_expiry_days") {
        record_ssl_expiry_days(website_id, days, now).await?;
    }

    apply_alert(None, Some(website_id), "health_check", 1, None).await?;

    Ok(())
}

fn payload_u64(payload: Option<&str>, key: &str) -> Option<u64> {
    let value: serde_json::Value = serde_json::from_str(payload?).ok()?;
    value.get(key)?.as_u64()
}

fn json_i32(value: &serde_json::Value, key: &str) -> Option<i32> {
    value.get(key)?.as_i64().map(|number| number.clamp(0, i32::MAX as i64) as i32)
}

async fn record_website_usage(
    website_id: u64,
    cpu: Option<i32>,
    memory: Option<i32>,
    disk: Option<i32>,
    now: Timestamp,
) -> laravel::Result<()> {
    let samples = [
        ("cpu_percent", cpu, CPU_WARNING_PERCENT, CPU_CRITICAL_PERCENT, "CPU usage"),
        (
            "memory_percent",
            memory,
            MEMORY_WARNING_PERCENT,
            MEMORY_CRITICAL_PERCENT,
            "Memory usage",
        ),
        (
            "disk_percent",
            disk,
            DISK_WARNING_PERCENT,
            DISK_CRITICAL_PERCENT,
            "Disk usage",
        ),
    ];

    for (metric_name, value, warning, critical, label) in samples {
        if let Some(value) = value {
            record_metric(None, Some(website_id), metric_name, value, now).await?;
            evaluate_upper_alert(None, Some(website_id), metric_name, value, warning, critical, label).await?;
        }
    }

    Ok(())
}

async fn record_ssl_expiry_days(website_id: u64, days: i32, now: Timestamp) -> laravel::Result<()> {
    record_metric(None, Some(website_id), "ssl_expiry_days", days, now).await?;
    evaluate_ssl_alert(website_id, days).await?;
    Ok(())
}

async fn record_metric(
    node_id: Option<u64>,
    website_id: Option<u64>,
    metric: &str,
    value: i32,
    recorded_at: Timestamp,
) -> laravel::Result<()> {
    create!(MonitoringMetric {
        node_id,
        website_id,
        metric,
        value,
        recorded_at,
    })
    .await?;

    Ok(())
}

async fn open_alerts(
    node_id: Option<u64>,
    website_id: Option<u64>,
    metric: &str,
) -> laravel::Result<Vec<MonitoringAlert>> {
    let alerts = MonitoringAlert::query()
        .filter(MonitoringAlert::status.eq("open") & MonitoringAlert::metric.eq(metric))
        .get()
        .await?;

    Ok(alerts
        .into_iter()
        .filter(|alert| alert.node_id == node_id && alert.website_id == website_id)
        .collect())
}

async fn evaluate_upper_alert(
    node_id: Option<u64>,
    website_id: Option<u64>,
    metric: &str,
    value: i32,
    warning: i32,
    critical: i32,
    label: &str,
) -> laravel::Result<()> {
    let desired = if value >= critical {
        Some(("critical", critical, format!("{label} is {value}% (critical threshold {critical}%).")))
    } else if value >= warning {
        Some(("warning", warning, format!("{label} is {value}% (warning threshold {warning}%).")))
    } else {
        None
    };

    apply_alert(node_id, website_id, metric, value, desired).await
}

async fn evaluate_ssl_alert(website_id: u64, days: i32) -> laravel::Result<()> {
    let desired = if days <= 0 {
        Some(("critical", 0, "SSL certificate has expired.".to_owned()))
    } else if days <= SSL_CRITICAL_DAYS {
        Some((
            "critical",
            SSL_CRITICAL_DAYS,
            format!("SSL certificate expires in {days} days (critical threshold {SSL_CRITICAL_DAYS} days)."),
        ))
    } else if days <= SSL_WARNING_DAYS {
        Some((
            "warning",
            SSL_WARNING_DAYS,
            format!("SSL certificate expires in {days} days (warning threshold {SSL_WARNING_DAYS} days)."),
        ))
    } else {
        None
    };

    apply_alert(None, Some(website_id), "ssl_expiry_days", days, desired).await?;
    Ok(())
}

async fn apply_alert(
    node_id: Option<u64>,
    website_id: Option<u64>,
    metric: &str,
    value: i32,
    desired: Option<(&str, i32, String)>,
) -> laravel::Result<()> {
    let now: Timestamp = laravel::now().into();
    let existing = open_alerts(node_id, website_id, metric).await?;

    match desired {
        Some((severity, threshold, message)) => {
            let mut alerts = existing.into_iter();
            if let Some(mut alert) = alerts.next() {
                update!(alert {
                    severity,
                    message: message.as_str(),
                    value,
                    threshold,
                })
                .await?;
            } else {
                create!(MonitoringAlert {
                    node_id,
                    website_id,
                    metric,
                    severity,
                    message: message.as_str(),
                    value,
                    threshold,
                    status: "open",
                    triggered_at: now,
                    resolved_at: None::<Timestamp>,
                })
                .await?;

                let title = format!("Monitoring alert: {metric}");
                if let Some(website_id) = website_id {
                    if let Some(website) = Website::query()
                        .filter(Website::id.eq(website_id))
                        .first()
                        .await?
                    {
                        notifications::notify_tenant_typed(
                            website.tenant_id,
                            notifications::TYPE_MONITORING,
                            &title,
                            &message,
                            severity,
                            Some(&format!("/websites/{website_id}")),
                        )
                        .await?;
                    }
                } else if node_id.is_some() {
                    notifications::notify_admins_typed(
                        notifications::TYPE_MONITORING,
                        &title,
                        &message,
                        severity,
                        Some("/admin/monitoring"),
                    )
                    .await?;
                }
            }
        }
        None => {
            for mut alert in existing {
                update!(alert {
                    status: "resolved",
                    resolved_at: Some(now),
                })
                .await?;
            }
        }
    }

    Ok(())
}

/// Whole days until `expires_at`. Returns 0 when the certificate is already expired.
fn days_until(now: Timestamp, expires_at: Timestamp) -> i32 {
    if expires_at <= now {
        return 0;
    }

    for day in 1_i64..=3650 {
        if expires_at <= now + ToSpan::hours(day * 24) {
            return day as i32;
        }
    }

    3650
}
