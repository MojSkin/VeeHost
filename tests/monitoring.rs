use app::models::{
    Domain, MonitoringAlert, MonitoringMetric, Node, NodeMetric, Role, SslCertificate, Tenant, User, Website,
};
use app::support::monitoring;
use app::support::permissions as catalog;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use veehost_protocol::HeartbeatMetrics;

async fn admin() -> laravel::Result<User> {
    let admin = User::factory().create().await?;
    let role = Role::query()
        .filter(Role::name.eq(catalog::ADMIN_ROLE))
        .first_or_fail()
        .await?;
    admin.roles().attach(role.id).await?;
    Ok(admin)
}

fn unique() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64
}

async fn node() -> laravel::Result<Node> {
    let value = unique();
    create!(Node {
        name: format!("monitor-node-{value}"),
        hostname: Some("monitor.example.com".to_owned()),
        ip_address: Some("203.0.113.20".to_owned()),
        status: "online",
        last_seen_at: Some(laravel::now()),
    })
    .await
}

async fn website(user: &User, node_id: Option<u64>) -> laravel::Result<Website> {
    let value = unique();
    let tenant = create!(Tenant {
        name: format!("Monitor Tenant {value}"),
        slug: format!("monitor-tenant-{value}"),
        owner_id: Some(user.id),
        status: "active",
    })
    .await?;

    create!(Website {
        tenant_id: tenant.id,
        owner_id: Some(user.id),
        node_id,
        name: format!("Monitor Site {value}"),
        slug: format!("monitor-site-{value}"),
        primary_domain: None,
        website_type: "static",
        document_root: "public",
        status: "active",
        php_version: None,
        upstream_port: None,
    })
    .await
}

#[laravel::test]
async fn node_metrics_create_metrics_and_deduplicate_and_resolve_alerts(
    app: Application,
) -> laravel::Result<()> {
    let _ = app;
    let node = node().await?;

    monitoring::record_node_metrics(
        node.id,
        &HeartbeatMetrics {
            cpu_percent: Some(96),
            memory_percent: Some(50),
            disk_percent: Some(87),
            load_1: Some(1),
            load_5: None,
            load_15: None,
        },
    )
    .await?;

    let metrics = MonitoringMetric::query()
        .filter(MonitoringMetric::node_id.eq(node.id))
        .get()
        .await?;
    assert_eq!(metrics.len(), 3);
    assert!(metrics.iter().any(|metric| metric.metric == "cpu_percent" && metric.value == 96));
    assert!(metrics.iter().any(|metric| metric.metric == "disk_percent" && metric.value == 87));

    let alerts = MonitoringAlert::query()
        .filter(MonitoringAlert::node_id.eq(node.id) & MonitoringAlert::status.eq("open"))
        .get()
        .await?;
    assert_eq!(alerts.len(), 2);
    assert!(alerts.iter().any(|alert| alert.metric == "cpu_percent" && alert.severity == "critical"));
    assert!(alerts.iter().any(|alert| alert.metric == "disk_percent" && alert.severity == "warning"));

    monitoring::record_node_metrics(
        node.id,
        &HeartbeatMetrics {
            cpu_percent: Some(97),
            memory_percent: Some(50),
            disk_percent: Some(50),
            load_1: None,
            load_5: None,
            load_15: None,
        },
    )
    .await?;

    let open_alerts = MonitoringAlert::query()
        .filter(MonitoringAlert::node_id.eq(node.id) & MonitoringAlert::status.eq("open"))
        .get()
        .await?;
    assert_eq!(open_alerts.len(), 1);
    assert_eq!(open_alerts[0].metric, "cpu_percent");
    assert_eq!(open_alerts[0].value, 97);

    let resolved_disk = MonitoringAlert::query()
        .filter(
            MonitoringAlert::node_id.eq(node.id)
                & MonitoringAlert::metric.eq("disk_percent")
                & MonitoringAlert::status.eq("resolved"),
        )
        .get()
        .await?;
    assert_eq!(resolved_disk.len(), 1);
    assert!(resolved_disk[0].resolved_at.is_some());

    Ok(())
}

#[laravel::test]
async fn website_metrics_record_node_usage_and_ssl_expiry_alerts(app: Application) -> laravel::Result<()> {
    let _ = app;
    let user = admin().await?;
    let node = node().await?;
    let site = website(&user, Some(node.id)).await?;

    create!(NodeMetric {
        node_id: node.id,
        cpu_percent: Some(40),
        memory_percent: Some(60),
        disk_percent: Some(96),
        load_1: None,
        load_5: None,
        load_15: None,
        recorded_at: laravel::now(),
    })
    .await?;

    let domain = create!(Domain {
        website_id: site.id,
        tenant_id: site.tenant_id,
        name: format!("monitor-{}.example.com", unique()),
        kind: "primary",
        status: "active",
        ssl_enabled: true,
    })
    .await?;

    create!(SslCertificate {
        website_id: site.id,
        domain_id: domain.id,
        common_name: domain.name.clone(),
        provider: "letsencrypt",
        status: "issued",
        auto_renew: true,
        issued_at: Some(laravel::now()),
        expires_at: Some(laravel::now() + ToSpan::hours(5 * 24)),
    })
    .await?;

    monitoring::collect_website_metrics(&site).await?;

    let metrics = MonitoringMetric::query()
        .filter(MonitoringMetric::website_id.eq(site.id))
        .get()
        .await?;
    assert_eq!(metrics.len(), 4);
    assert!(metrics.iter().any(|metric| metric.metric == "cpu_percent" && metric.value == 40));
    assert!(metrics.iter().any(|metric| metric.metric == "memory_percent" && metric.value == 60));
    assert!(metrics.iter().any(|metric| metric.metric == "disk_percent" && metric.value == 96));

    let expiry = metrics
        .iter()
        .find(|metric| metric.metric == "ssl_expiry_days")
        .expect("ssl expiry metric");
    assert!((4..=5).contains(&expiry.value), "expiry days was {}", expiry.value);

    let alerts = MonitoringAlert::query()
        .filter(MonitoringAlert::website_id.eq(site.id) & MonitoringAlert::status.eq("open"))
        .get()
        .await?;
    assert!(
        alerts
            .iter()
            .any(|alert| alert.metric == "ssl_expiry_days" && alert.severity == "critical")
    );
    assert!(
        alerts
            .iter()
            .any(|alert| alert.metric == "disk_percent" && alert.severity == "critical")
    );

    Ok(())
}

#[laravel::test]
async fn monitoring_page_shows_metrics_and_alerts(app: Application) -> laravel::Result<()> {
    let user = admin().await?;
    let node = node().await?;

    monitoring::record_node_metrics(
        node.id,
        &HeartbeatMetrics {
            cpu_percent: Some(99),
            memory_percent: None,
            disk_percent: None,
            load_1: None,
            load_5: None,
            load_15: None,
        },
    )
    .await?;

    let page = app.get("/admin/monitoring").acting_as(&user).await.assert_inertia();
    assert_eq!(
        page.prop("metrics.0.target").and_then(|value| value.as_str()),
        Some("node")
    );
    assert_eq!(
        page.prop("metrics.0.metric").and_then(|value| value.as_str()),
        Some("cpu_percent")
    );
    assert_eq!(
        page.prop("alerts.0.severity").and_then(|value| value.as_str()),
        Some("critical")
    );
    assert_eq!(
        page.prop("alerts.0.status").and_then(|value| value.as_str()),
        Some("open")
    );

    Ok(())
}
