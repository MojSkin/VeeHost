use app::models::{Domain, Node, NodeJob, SslCertificate, SslDeployment, SslRenewal, Tenant, Website};
use app::support::ssl;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::json;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn unique_id() -> u64 {
    let n = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64;
    20_000_000 + (t % 1_000_000_000) + n
}

async fn node() -> laravel::Result<Node> {
    let id = unique_id();
    create!(Node {
        name: format!("auto-ssl-node-{id}"),
        hostname: Some("auto-ssl.example.com".to_owned()),
        ip_address: Some("203.0.113.30".to_owned()),
        status: "online",
        last_seen_at: Some(laravel::now()),
    })
    .await
}

async fn site(node_id: Option<u64>) -> laravel::Result<(Website, Domain)> {
    let id = unique_id();
    let tenant = create!(Tenant {
        parent_id: None,
        name: format!("Auto SSL Tenant {id}"),
        slug: format!("auto-ssl-tenant-{id}"),
        owner_id: None,
        status: "active",
    })
    .await?;

    let name = format!("auto-ssl-{id}.example.com");
    let website = create!(Website {
        tenant_id: tenant.id,
        node_id,
        name: format!("Auto SSL Site {id}"),
        slug: format!("auto-ssl-site-{id}"),
        primary_domain: Some(name.clone()),
        website_type: "static",
        document_root: "public",
        status: "active",
    })
    .await?;

    let domain = create!(Domain {
        website_id: website.id,
        tenant_id: tenant.id,
        name,
        kind: "primary",
        status: "active",
        ssl_enabled: true,
    })
    .await?;

    Ok((website, domain))
}

async fn certificate(
    website: &Website,
    domain: &Domain,
    status: &str,
    auto_renew: bool,
    expires_hours: i64,
) -> laravel::Result<SslCertificate> {
    create!(SslCertificate {
        website_id: website.id,
        domain_id: domain.id,
        common_name: domain.name.clone(),
        provider: "letsencrypt",
        status,
        auto_renew,
        issued_at: Some(laravel::now()),
        expires_at: Some(laravel::now() + ToSpan::hours(expires_hours)),
    })
    .await
}

#[laravel::test]
async fn automation_renews_only_due_auto_renew_certificates_with_node_jobs(app: Application) -> laravel::Result<()> {
    let _ = app;
    let node = node().await?;

    let (due_site, due_domain) = site(Some(node.id)).await?;
    let due = certificate(&due_site, &due_domain, "issued", true, 5 * 24).await?;

    let (far_site, far_domain) = site(Some(node.id)).await?;
    let far = certificate(&far_site, &far_domain, "issued", true, 60 * 24).await?;

    let (disabled_site, disabled_domain) = site(Some(node.id)).await?;
    let disabled = certificate(&disabled_site, &disabled_domain, "issued", false, 5 * 24).await?;

    let (no_node_site, no_node_domain) = site(None).await?;
    let no_node = certificate(&no_node_site, &no_node_domain, "issued", true, 5 * 24).await?;

    let renewed = ssl::automate_renewals().await?;
    assert!(renewed >= 1);

    let due = SslCertificate::query().filter(SslCertificate::id.eq(due.id)).first_or_fail().await?;
    assert_eq!(due.status, "pending");
    let renewal = SslRenewal::query()
        .filter(SslRenewal::ssl_certificate_id.eq(due.id))
        .first_or_fail()
        .await?;
    assert_eq!(renewal.status, "pending");

    let jobs = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id))
        .order_by(NodeJob::id.asc())
        .get()
        .await?;
    let renew_job = jobs.iter().find(|job| job.kind == "ssl.renew").expect("ssl.renew job");
    let payload: serde_json::Value =
        serde_json::from_str(renew_job.payload.as_deref().expect("payload")).unwrap();
    assert_eq!(payload["certificate_id"].as_u64(), Some(due.id));
    assert_eq!(payload["website_id"].as_u64(), Some(due_site.id));
    assert_eq!(payload["domain"].as_str(), Some(due_domain.name.as_str()));
    assert!(jobs.iter().any(|job| job.kind == "nginx.apply_site"));

    for untouched in [far.id, disabled.id, no_node.id] {
        assert_eq!(
            SslRenewal::query()
                .filter(SslRenewal::ssl_certificate_id.eq(untouched))
                .count()
                .await?,
            0
        );
        let cert = SslCertificate::query()
            .filter(SslCertificate::id.eq(untouched))
            .first_or_fail()
            .await?;
        assert_eq!(cert.status, "issued");
    }

    Ok(())
}

#[laravel::test]
async fn completed_renewal_queues_ssl_deploy_and_deploy_result_marks_active(
    app: Application,
) -> laravel::Result<()> {
    let _ = app;
    let node = node().await?;
    let (website, domain) = site(Some(node.id)).await?;

    let cert = certificate(&website, &domain, "pending", true, 24).await?;
    create!(SslRenewal {
        ssl_certificate_id: cert.id,
        status: "pending",
        attempted_at: None,
        message: None,
    })
    .await?;

    let payload = json!({
        "certificate_id": cert.id,
        "website_id": website.id,
        "domain_id": domain.id,
        "domain": domain.name,
    })
    .to_string();

    ssl::apply_job_result(
        "ssl.renew",
        Some(&payload),
        true,
        false,
        Some("{\"domain\":\"renewed.example.com\"}"),
        None,
    )
    .await?;

    let cert = SslCertificate::query().filter(SslCertificate::id.eq(cert.id)).first_or_fail().await?;
    assert_eq!(cert.status, "issued");
    assert!(cert.expires_at.is_some());

    let deployment = SslDeployment::query()
        .filter(SslDeployment::ssl_certificate_id.eq(cert.id))
        .first_or_fail()
        .await?;
    assert_eq!(deployment.status, "pending");
    assert_eq!(deployment.node_id, Some(node.id));

    let jobs = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id) & NodeJob::kind.eq("ssl.deploy"))
        .get()
        .await?;
    assert_eq!(jobs.len(), 1);
    let job_payload: serde_json::Value =
        serde_json::from_str(jobs[0].payload.as_deref().expect("payload")).unwrap();
    assert_eq!(job_payload["certificate_id"].as_u64(), Some(cert.id));

    ssl::apply_job_result(
        "ssl.deploy",
        Some(&payload),
        true,
        false,
        Some("{\"domain\":\"deployed.example.com\"}"),
        None,
    )
    .await?;

    let deployment = SslDeployment::query()
        .filter(SslDeployment::id.eq(deployment.id))
        .first_or_fail()
        .await?;
    assert_eq!(deployment.status, "completed");
    assert!(deployment.applied_at.is_some());
    let cert = SslCertificate::query().filter(SslCertificate::id.eq(cert.id)).first_or_fail().await?;
    assert_eq!(cert.status, "active");

    let (failed_site, failed_domain) = site(Some(node.id)).await?;
    let failed_cert = certificate(&failed_site, &failed_domain, "issued", true, 24).await?;
    create!(SslDeployment {
        ssl_certificate_id: failed_cert.id,
        node_id: Some(node.id),
        status: "pending",
        applied_at: None,
        message: None,
    })
    .await?;
    let failed_payload = json!({ "certificate_id": failed_cert.id }).to_string();
    ssl::apply_job_result(
        "ssl.deploy",
        Some(&failed_payload),
        false,
        false,
        None,
        Some("reload failed"),
    )
    .await?;

    let failed_deployment = SslDeployment::query()
        .filter(SslDeployment::ssl_certificate_id.eq(failed_cert.id))
        .first_or_fail()
        .await?;
    assert_eq!(failed_deployment.status, "failed");
    assert!(failed_deployment.applied_at.is_none());
    assert_eq!(failed_deployment.message.as_deref(), Some("reload failed"));

    Ok(())
}
