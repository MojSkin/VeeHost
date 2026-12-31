use app::models::{Domain, SslCertificate, SslDeployment, SslDomain, SslRenewal, Tenant, Website};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn ssl_certificates_link_domains_renewals_and_deployments(app: Application) -> laravel::Result<()> {
    let _ = &app;

    let tenant = create!(Tenant {
        parent_id: None,
        name: "SSL Tenant",
        slug: "ssl-tenant",
        owner_id: None,
        status: "active",
    })
    .await?;

    let site = create!(Website {
        tenant_id: tenant.id,
        name: "Secure Site",
        slug: "secure-site",
        website_type: "static",
        document_root: "public",
        status: "pending",
    })
    .await?;

    let domain = create!(Domain {
        website_id: site.id,
        tenant_id: tenant.id,
        name: "secure.example.com",
        kind: "primary",
        status: "active",
        ssl_enabled: false,
    })
    .await?;

    let certificate = create!(SslCertificate {
        website_id: site.id,
        domain_id: domain.id,
        common_name: "secure.example.com".to_owned(),
        provider: "letsencrypt",
        status: "issued",
        auto_renew: true,
        issued_at: Some(laravel::now()),
        expires_at: Some(laravel::now()),
    })
    .await?;

    create!(SslDomain {
        ssl_certificate_id: certificate.id,
        domain_id: domain.id,
    })
    .await?;

    create!(SslRenewal {
        ssl_certificate_id: certificate.id,
        status: "completed",
        attempted_at: Some(laravel::now()),
        message: Some("Renewed".to_owned()),
    })
    .await?;

    create!(SslDeployment {
        ssl_certificate_id: certificate.id,
        node_id: None,
        status: "completed",
        applied_at: Some(laravel::now()),
        message: None,
    })
    .await?;

    assert_eq!(
        SslCertificate::query()
            .filter(SslCertificate::website_id.eq(site.id))
            .count()
            .await?,
        1
    );
    assert_eq!(
        SslDomain::query()
            .filter(SslDomain::ssl_certificate_id.eq(certificate.id))
            .count()
            .await?,
        1
    );
    assert_eq!(
        SslRenewal::query()
            .filter(SslRenewal::ssl_certificate_id.eq(certificate.id))
            .count()
            .await?,
        1
    );
    assert_eq!(
        SslDeployment::query()
            .filter(SslDeployment::ssl_certificate_id.eq(certificate.id))
            .count()
            .await?,
        1
    );
    assert_eq!(site.ssl_certificates().count().await?, 1);

    Ok(())
}
