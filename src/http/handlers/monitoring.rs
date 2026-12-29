use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{MonitoringAlert, MonitoringMetric, User};
use crate::support::{access, permissions};

#[derive(Serialize)]
pub struct MetricRow {
    pub id: u64,
    pub target: String,
    pub target_id: u64,
    pub metric: String,
    pub value: i32,
    pub recorded_at: String,
}

#[derive(Serialize)]
pub struct AlertRow {
    pub id: u64,
    pub target: String,
    pub target_id: u64,
    pub metric: String,
    pub severity: String,
    pub message: String,
    pub value: i32,
    pub threshold: i32,
    pub status: String,
    pub triggered_at: String,
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    access::authorize(&user, permissions::NODES_VIEW).await?;

    let metrics = MonitoringMetric::query()
        .order_by(MonitoringMetric::id.desc())
        .get()
        .await?;
    let mut metric_rows = Vec::with_capacity(metrics.len());
    for metric in metrics {
        let (target, target_id) = if let Some(node_id) = metric.node_id {
            ("node".to_owned(), node_id)
        } else if let Some(website_id) = metric.website_id {
            ("website".to_owned(), website_id)
        } else {
            continue;
        };
        metric_rows.push(MetricRow {
            id: metric.id,
            target,
            target_id,
            metric: metric.metric,
            value: metric.value,
            recorded_at: metric.recorded_at.to_string(),
        });
    }

    let alerts = MonitoringAlert::query()
        .order_by(MonitoringAlert::id.desc())
        .get()
        .await?;
    let mut alert_rows = Vec::with_capacity(alerts.len());
    for alert in alerts {
        let (target, target_id) = if let Some(node_id) = alert.node_id {
            ("node".to_owned(), node_id)
        } else if let Some(website_id) = alert.website_id {
            ("website".to_owned(), website_id)
        } else {
            continue;
        };
        alert_rows.push(AlertRow {
            id: alert.id,
            target,
            target_id,
            metric: alert.metric,
            severity: alert.severity,
            message: alert.message,
            value: alert.value,
            threshold: alert.threshold,
            status: alert.status,
            triggered_at: alert.triggered_at.to_string(),
        });
    }

    Ok(inertia::render(
        "Admin/Monitoring",
        props! { metrics => metric_rows, alerts => alert_rows },
    ))
}

pub async fn resolve(user: Authenticated<User>, Params(alert_id): Params<u64>) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::NODES_MANAGE).await?;

    let Some(mut alert) = MonitoringAlert::query()
        .filter(MonitoringAlert::id.eq(alert_id))
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    update!(alert {
        status: "resolved",
        resolved_at: Some(laravel::now()),
    })
    .await?;

    Ok(Redirect::to("/admin/monitoring").with("status", "Alert resolved."))
}
