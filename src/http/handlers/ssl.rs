use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{Domain, SslCertificate, SslDeployment, SslDomain, SslRenewal, User, Website, WebsitePolicy};
use crate::support::{access, audit, hosting, permissions};

async fn managed_website(user: &User, website_id: u64) -> laravel::Result<Website> {
    access::authorize(user, permissions::DOMAINS_MANAGE).await?;

    let Some(website) = Website::query().filter(Website::id.eq(website_id)).first().await? else {
        return Err(laravel::abort(404));
    };

    if !WebsitePolicy::manage(user, &website).await? {
        return Err(laravel::abort(403));
    }

    Ok(website)
}

/// Request a certificate for an active domain. The agent issues and deploys it later.
pub async fn issue(user: Authenticated<User>, Params(domain_id): Params<u64>) -> laravel::Result<Redirect> {
    let Some(domain) = Domain::query().filter(Domain::id.eq(domain_id)).first().await? else {
        return Err(laravel::abort(404));
    };

    let website = managed_website(&user, domain.website_id).await?;

    if domain.status != "active" {
        invalid!(domain => "Only an active domain can get a certificate.");
    }

    let existing = SslCertificate::query()
        .filter(SslCertificate::domain_id.eq(domain.id))
        .order_by(SslCertificate::id.desc())
        .first()
        .await?;

    if existing.is_some_and(|certificate| matches!(certificate.status.as_str(), "pending" | "issued" | "active")) {
        return Err(laravel::abort_with(409, "This domain already has a certificate."));
    }

    let certificate = create!(SslCertificate {
        website_id: website.id,
        domain_id: domain.id,
        common_name: &domain.name,
        provider: "letsencrypt",
        status: "pending",
        auto_renew: true,
        issued_at: None,
        expires_at: None,
    })
    .await?;

    create!(SslDomain {
        ssl_certificate_id: certificate.id,
        domain_id: domain.id,
    })
    .await?;

    let mut domain = domain;
    update!(domain { ssl_enabled: true }).await?;

    create!(SslDeployment {
        ssl_certificate_id: certificate.id,
        node_id: website.node_id,
        status: "pending",
        applied_at: None,
        message: Some("Waiting for the agent to issue and deploy the certificate.".to_owned()),
    })
    .await?;

    if website.node_id.is_some() {
        hosting::queue_job(
            &website,
            "ssl.issue",
            serde_json::json!({
                "certificate_id": certificate.id,
                "website_id": website.id,
                "domain_id": domain.id,
                "domain": domain.name,
                "provider": certificate.provider,
            }),
        )
        .await?;
    }

    audit::record(
        Some(&user),
        "ssl.issue_requested",
        &format!(
            "Requested a certificate for '{}' on website '{}'",
            domain.name, website.name
        ),
    )
    .await?;

    Ok(Redirect::to("/websites").with(
        "status",
        format!("Certificate issuance for {} was queued.", domain.name),
    ))
}

/// Request a renewal for an existing certificate.
pub async fn renew(user: Authenticated<User>, Params(certificate_id): Params<u64>) -> laravel::Result<Redirect> {
    let Some(mut certificate) = SslCertificate::query()
        .filter(SslCertificate::id.eq(certificate_id))
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    let website = managed_website(&user, certificate.website_id).await?;

    if certificate.status == "revoked" {
        invalid!(certificate => "A revoked certificate cannot be renewed.");
    }

    create!(SslRenewal {
        ssl_certificate_id: certificate.id,
        status: "pending",
        attempted_at: None,
        message: None,
    })
    .await?;

    update!(certificate { status: "pending" }).await?;

    if website.node_id.is_some() {
        hosting::queue_job(
            &website,
            "ssl.renew",
            serde_json::json!({
                "certificate_id": certificate.id,
                "website_id": website.id,
                "domain_id": certificate.domain_id,
                "domain": certificate.common_name,
            }),
        )
        .await?;
    }

    audit::record(
        Some(&user),
        "ssl.renewal_requested",
        &format!(
            "Requested certificate renewal for '{}' on website '{}'",
            certificate.common_name, website.name
        ),
    )
    .await?;

    Ok(Redirect::to("/websites").with("status", format!("Renewal for {} was queued.", certificate.common_name)))
}
