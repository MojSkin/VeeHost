use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};
use veehost_protocol::HeartbeatMetrics;

use crate::models::{MonitoringAlert, MonitoringMetric, NodeMetric, SslCertificate, Website};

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
            let samples = [
                ("cpu_percent", metric.cpu_percent, CPU_WARNING_PERCENT, CPU_CRITICAL_PERCENT, "CPU usage"),
                (
                    "memory_percent",
                    metric.memory_percent,
                    MEMORY_WARNING_PERCENT,
                    MEMORY_CRITICAL_PERCENT,
                    "Memory usage",
                ),
                (
                    "disk_percent",
                    metric.disk_percent,
                    DISK_WARNING_PERCENT,
                    DISK_CRITICAL_PERCENT,
                    "Disk usage",
                ),
            ];

            for (metric_name, value, warning, critical, label) in samples {
                if let Some(value) = value {
                    record_metric(None, Some(website.id), metric_name, value, now).await?;
                    evaluate_upper_alert(None, Some(website.id), metric_name, value, warning, critical, label).await?;
                }
            }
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
        record_metric(None, Some(website.id), "ssl_expiry_days", days, now).await?;
        evaluate_ssl_alert(website.id, days).await?;
    }

    Ok(())
}

/// Collect website metrics for every website.
pub async fn collect_all_websites() -> laravel::Result<usize> {
    let websites = Website::query().get().await?;
    for website in &websites {
        collect_website_metrics(website).await?;
    }

    Ok(websites.len())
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
