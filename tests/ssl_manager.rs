use app::models::{
    Domain, Node, NodeJob, Role, SslCertificate, SslDeployment, SslDomain, SslRenewal, Tenant, User, Website,
    WebsiteWebServerConfig,
};
use app::support::permissions as catalog;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

async fn customer() -> laravel::Result<User> {
    let user = User::factory().create().await?;
    let role = Role::query()
        .filter(Role::name.eq(catalog::CUSTOMER_ROLE))
        .first_or_fail()
        .await?;
    user.roles().attach(role.id).await?;
    Ok(user)
}

async fn node() -> laravel::Result<Node> {
    create!(Node {
        name: "ssl-node",
        hostname: Some("ssl.example.com".to_owned()),
        ip_address: Some("203.0.113.20".to_owned()),
        status: "online",
        last_seen_at: Some(laravel::now()),
    })
    .await
}

async fn site(user: &User, node_id: Option<u64>) -> laravel::Result<(Website, Domain)> {
    let tenant = create!(Tenant {
        parent_id: None,
        name: "SSL Manager Tenant",
        slug: format!("ssl-manager-tenant-{}", user.id),
        owner_id: Some(user.id),
        status: "active",
    })
    .await?;

    let website = create!(Website {
        tenant_id: tenant.id,
        owner_id: Some(user.id),
        node_id,
        name: "SSL Site",
        slug: format!("ssl-site-{}", user.id),
        primary_domain: Some(format!("ssl-{}.example.com", user.id)),
        website_type: "static",
        document_root: "public",
        status: "pending",
    })
    .await?;

    let domain = create!(Domain {
        website_id: website.id,
        tenant_id: tenant.id,
        name: format!("ssl-{}.example.com", user.id),
        kind: "primary",
        status: "active",
        ssl_enabled: false,
    })
    .await?;

    Ok((website, domain))
}

#[laravel::test]
async fn issue_creates_certificate_links_domain_and_queues_job(app: Application) -> laravel::Result<()> {
    let user = customer().await?;
    let node = node().await?;
    let (website, domain) = site(&user, Some(node.id)).await?;

    app.post(format!("/domains/{}/ssl/issue", domain.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/websites");

    let certificate = SslCertificate::query()
        .filter(SslCertificate::domain_id.eq(domain.id))
        .first_or_fail()
        .await?;
    assert_eq!(certificate.website_id, website.id);
    assert_eq!(certificate.common_name, domain.name);
    assert_eq!(certificate.provider, "letsencrypt");
    assert_eq!(certificate.status, "pending");
    assert!(certificate.auto_renew);

    assert_eq!(
        SslDomain::query()
            .filter(SslDomain::ssl_certificate_id.eq(certificate.id) & SslDomain::domain_id.eq(domain.id))
            .count()
            .await?,
        1
    );

    let domain = Domain::query().filter(Domain::id.eq(domain.id)).first_or_fail().await?;
    assert!(domain.ssl_enabled);

    let deployment = SslDeployment::query()
        .filter(SslDeployment::ssl_certificate_id.eq(certificate.id))
        .first_or_fail()
        .await?;
    assert_eq!(deployment.status, "pending");
    assert_eq!(deployment.node_id, Some(node.id));

    let jobs = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id))
        .order_by(NodeJob::id.asc())
        .get()
        .await?;
    assert_eq!(jobs.len(), 2);
    assert_eq!(jobs[0].kind, "ssl.issue");
    assert_eq!(jobs[1].kind, "nginx.apply_site");
    assert!(jobs.iter().all(|job| job.status == "pending"));

    let nginx = WebsiteWebServerConfig::query()
        .filter(WebsiteWebServerConfig::website_id.eq(website.id) & WebsiteWebServerConfig::engine.eq("nginx"))
        .order_by(WebsiteWebServerConfig::version.desc())
        .first_or_fail()
        .await?;
    assert!(nginx.config.contains("listen 443 ssl;"));
    assert!(nginx.config.contains(&format!(
        "ssl_certificate /etc/letsencrypt/live/{}/fullchain.pem;",
        domain.name
    )));
    assert!(nginx.config.contains(&format!(
        "ssl_certificate_key /etc/letsencrypt/live/{}/privkey.pem;",
        domain.name
    )));

    app.post(format!("/domains/{}/ssl/issue", domain.id))
        .acting_as(&user)
        .await
        .assert_status(409);

    Ok(())
}

#[laravel::test]
async fn renew_creates_renewal_and_queues_job(app: Application) -> laravel::Result<()> {
    let user = customer().await?;
    let node = node().await?;
    let (website, domain) = site(&user, Some(node.id)).await?;

    let certificate = create!(SslCertificate {
        website_id: website.id,
        domain_id: domain.id,
        common_name: "ssl-renew.example.com",
        provider: "letsencrypt",
        status: "issued",
        auto_renew: true,
        issued_at: Some(laravel::now()),
        expires_at: Some(laravel::now()),
    })
    .await?;

    app.post(format!("/ssl-certificates/{}/renew", certificate.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/websites");

    let renewal = SslRenewal::query()
        .filter(SslRenewal::ssl_certificate_id.eq(certificate.id))
        .first_or_fail()
        .await?;
    assert_eq!(renewal.status, "pending");

    let certificate = SslCertificate::query()
        .filter(SslCertificate::id.eq(certificate.id))
        .first_or_fail()
        .await?;
    assert_eq!(certificate.status, "pending");

    let jobs = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id))
        .order_by(NodeJob::id.asc())
        .get()
        .await?;
    assert_eq!(jobs.len(), 2);
    assert_eq!(jobs[0].kind, "ssl.renew");
    assert_eq!(jobs[1].kind, "nginx.apply_site");

    Ok(())
}

#[laravel::test]
async fn other_customers_cannot_issue_or_renew(app: Application) -> laravel::Result<()> {
    let owner = customer().await?;
    let stranger = customer().await?;
    let (website, domain) = site(&owner, None).await?;

    let certificate = create!(SslCertificate {
        website_id: website.id,
        domain_id: domain.id,
        common_name: "ssl-private.example.com",
        provider: "letsencrypt",
        status: "issued",
        auto_renew: true,
        issued_at: Some(laravel::now()),
        expires_at: Some(laravel::now()),
    })
    .await?;

    app.post(format!("/domains/{}/ssl/issue", domain.id))
        .acting_as(&stranger)
        .await
        .assert_forbidden();

    app.post(format!("/ssl-certificates/{}/renew", certificate.id))
        .acting_as(&stranger)
        .await
        .assert_forbidden();

    app.post(format!("/domains/{}/ssl/enable", domain.id))
        .acting_as(&stranger)
        .await
        .assert_forbidden();

    app.post(format!("/domains/{}/ssl/renew", domain.id))
        .acting_as(&stranger)
        .await
        .assert_forbidden();

    app.post(format!("/ssl-certificates/{}/deploy", certificate.id))
        .acting_as(&stranger)
        .await
        .assert_forbidden();

    assert_eq!(
        SslCertificate::query()
            .filter(SslCertificate::domain_id.eq(domain.id))
            .count()
            .await?,
        1
    );
    assert_eq!(SslRenewal::query().count().await?, 0);
    assert_eq!(SslDeployment::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn enable_issues_once_reuses_existing_and_requires_active_domain(app: Application) -> laravel::Result<()> {
    let user = customer().await?;
    let node = node().await?;
    let (website, domain) = site(&user, Some(node.id)).await?;

    app.post(format!("/domains/{}/ssl/enable", domain.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/websites");

    let certificate = SslCertificate::query()
        .filter(SslCertificate::domain_id.eq(domain.id))
        .first_or_fail()
        .await?;
    assert_eq!(certificate.status, "pending");

    let domain = Domain::query().filter(Domain::id.eq(domain.id)).first_or_fail().await?;
    assert!(domain.ssl_enabled);

    let jobs = NodeJob::query().filter(NodeJob::node_id.eq(node.id)).get().await?;
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].kind, "ssl.issue");

    // Enabling again while pending does not create another certificate or job.
    app.post(format!("/domains/{}/ssl/enable", domain.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/websites");
    assert_eq!(
        SslCertificate::query()
            .filter(SslCertificate::domain_id.eq(domain.id))
            .count()
            .await?,
        1
    );
    assert_eq!(NodeJob::query().filter(NodeJob::node_id.eq(node.id)).count().await?, 1);

    // An issued certificate is reused without another issuance request.
    let mut certificate = certificate;
    update!(certificate { status: "issued" }).await?;
    app.post(format!("/domains/{}/ssl/enable", domain.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/websites");
    assert_eq!(
        SslCertificate::query()
            .filter(SslCertificate::domain_id.eq(domain.id))
            .count()
            .await?,
        1
    );
    assert_eq!(NodeJob::query().filter(NodeJob::node_id.eq(node.id)).count().await?, 1);
    assert_eq!(SslDeployment::query().count().await?, 1);
    assert_eq!(website.id, certificate.website_id);

    // An inactive domain cannot enable SSL.
    let inactive = create!(Domain {
        website_id: website.id,
        tenant_id: website.tenant_id,
        name: format!("inactive-{}.example.com", user.id),
        kind: "alias",
        status: "inactive",
        ssl_enabled: false,
    })
    .await?;

    app.post(format!("/domains/{}/ssl/enable", inactive.id))
        .acting_as(&user)
        .from("/websites")
        .await
        .assert_redirect_back_with_errors(&["domain"]);

    assert_eq!(
        SslCertificate::query()
            .filter(SslCertificate::domain_id.eq(inactive.id))
            .count()
            .await?,
        0
    );

    Ok(())
}

#[laravel::test]
async fn domain_renew_requires_a_certificate_and_queues_job(app: Application) -> laravel::Result<()> {
    let user = customer().await?;
    let node = node().await?;
    let (website, domain) = site(&user, Some(node.id)).await?;

    app.post(format!("/domains/{}/ssl/renew", domain.id))
        .acting_as(&user)
        .from("/websites")
        .await
        .assert_redirect_back_with_errors(&["certificate"]);

    let certificate = create!(SslCertificate {
        website_id: website.id,
        domain_id: domain.id,
        common_name: "ssl-domain-renew.example.com",
        provider: "letsencrypt",
        status: "issued",
        auto_renew: true,
        issued_at: Some(laravel::now()),
        expires_at: Some(laravel::now()),
    })
    .await?;

    app.post(format!("/domains/{}/ssl/renew", domain.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/websites");

    assert_eq!(
        SslRenewal::query()
            .filter(SslRenewal::ssl_certificate_id.eq(certificate.id))
            .count()
            .await?,
        1
    );

    let certificate = SslCertificate::query()
        .filter(SslCertificate::id.eq(certificate.id))
        .first_or_fail()
        .await?;
    assert_eq!(certificate.status, "pending");

    let jobs = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id))
        .order_by(NodeJob::id.asc())
        .get()
        .await?;
    assert_eq!(jobs.len(), 2);
    assert_eq!(jobs[0].kind, "ssl.renew");
    assert_eq!(jobs[1].kind, "nginx.apply_site");

    Ok(())
}

#[laravel::test]
async fn deploy_requires_issued_certificate_active_domain_and_node(app: Application) -> laravel::Result<()> {
    let user = customer().await?;
    let node = node().await?;
    let (website, domain) = site(&user, Some(node.id)).await?;

    let mut certificate = create!(SslCertificate {
        website_id: website.id,
        domain_id: domain.id,
        common_name: "ssl-deploy.example.com",
        provider: "letsencrypt",
        status: "pending",
        auto_renew: true,
        issued_at: None,
        expires_at: None,
    })
    .await?;

    // A pending certificate cannot be deployed.
    app.post(format!("/ssl-certificates/{}/deploy", certificate.id))
        .acting_as(&user)
        .from("/websites")
        .await
        .assert_redirect_back_with_errors(&["certificate"]);
    assert_eq!(SslDeployment::query().count().await?, 0);
    assert_eq!(NodeJob::query().filter(NodeJob::node_id.eq(node.id)).count().await?, 0);

    update!(certificate { status: "issued" }).await?;

    app.post(format!("/ssl-certificates/{}/deploy", certificate.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/websites");

    let deployment = SslDeployment::query()
        .filter(SslDeployment::ssl_certificate_id.eq(certificate.id))
        .first_or_fail()
        .await?;
    assert_eq!(deployment.status, "pending");
    assert_eq!(deployment.node_id, Some(node.id));

    let domain = Domain::query().filter(Domain::id.eq(domain.id)).first_or_fail().await?;
    assert!(domain.ssl_enabled);

    let jobs = NodeJob::query().filter(NodeJob::node_id.eq(node.id)).get().await?;
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].kind, "ssl.deploy");

    // A revoked certificate cannot be deployed.
    update!(certificate { status: "revoked" }).await?;
    app.post(format!("/ssl-certificates/{}/deploy", certificate.id))
        .acting_as(&user)
        .from("/websites")
        .await
        .assert_redirect_back_with_errors(&["certificate"]);
    assert_eq!(SslDeployment::query().count().await?, 1);

    // A website without a node cannot deploy a certificate.
    let other = customer().await?;
    let (other_website, other_domain) = site(&other, None).await?;
    let other_certificate = create!(SslCertificate {
        website_id: other_website.id,
        domain_id: other_domain.id,
        common_name: "ssl-no-node.example.com",
        provider: "letsencrypt",
        status: "issued",
        auto_renew: true,
        issued_at: Some(laravel::now()),
        expires_at: Some(laravel::now()),
    })
    .await?;

    app.post(format!("/ssl-certificates/{}/deploy", other_certificate.id))
        .acting_as(&other)
        .from("/websites")
        .await
        .assert_redirect_back_with_errors(&["certificate"]);
    assert_eq!(SslDeployment::query().count().await?, 1);

    Ok(())
}
