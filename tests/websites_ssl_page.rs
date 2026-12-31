use app::models::{Domain, Role, SslCertificate, Tenant, User, Website};
use app::support::permissions as catalog;
use laravel::model::create;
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

#[laravel::test]
async fn websites_page_shows_domain_certificate_status_and_expiry(app: Application) -> laravel::Result<()> {
    let user = customer().await?;

    let tenant = create!(Tenant {
        parent_id: None,
        name: "SSL Page Tenant",
        slug: "ssl-page-tenant",
        owner_id: Some(user.id),
        status: "active",
    })
    .await?;

    let website = create!(Website {
        tenant_id: tenant.id,
        owner_id: Some(user.id),
        name: "SSL Page Site",
        slug: "ssl-page-site",
        primary_domain: Some("secure.example.com"),
        website_type: "static",
        document_root: "public",
        status: "active",
    })
    .await?;

    let secure_domain = create!(Domain {
        website_id: website.id,
        tenant_id: tenant.id,
        name: "secure.example.com",
        kind: "primary",
        status: "active",
        ssl_enabled: true,
    })
    .await?;

    create!(Domain {
        website_id: website.id,
        tenant_id: tenant.id,
        name: "plain.example.com",
        kind: "alias",
        status: "active",
        ssl_enabled: false,
    })
    .await?;

    let older = create!(SslCertificate {
        website_id: website.id,
        domain_id: secure_domain.id,
        common_name: "secure.example.com",
        provider: "letsencrypt",
        status: "failed",
        auto_renew: true,
        issued_at: None,
        expires_at: None,
    })
    .await?;

    let issued_at = laravel::now();
    let expires_at = issued_at.plus(laravel::time::ToSpan::days(90));
    let latest = create!(SslCertificate {
        website_id: website.id,
        domain_id: secure_domain.id,
        common_name: "secure.example.com",
        provider: "letsencrypt",
        status: "issued",
        auto_renew: true,
        issued_at: Some(issued_at),
        expires_at: Some(expires_at),
    })
    .await?;

    let page = app.get("/websites").acting_as(&user).await.assert_inertia();
    assert_eq!(
        page.prop("websites.0.domains.0.ssl_certificate_id")
            .and_then(|value| value.as_u64()),
        Some(latest.id)
    );
    assert_eq!(
        page.prop("websites.0.domains.0.ssl_status")
            .and_then(|value| value.as_str()),
        Some("issued")
    );
    assert!(
        page.prop("websites.0.domains.0.ssl_expires_at")
            .is_some_and(|value| !value.is_null())
    );

    assert_eq!(
        page.prop("websites.0.domains.1.ssl_certificate_id")
            .and_then(|value| value.as_u64()),
        None
    );
    assert_eq!(
        page.prop("websites.0.domains.1.ssl_status")
            .and_then(|value| value.as_str()),
        None
    );
    assert!(
        page.prop("websites.0.domains.1.ssl_expires_at")
            .is_some_and(|value| value.is_null())
    );
    assert_ne!(older.id, latest.id);

    Ok(())
}
