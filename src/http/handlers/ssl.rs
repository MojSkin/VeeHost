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

async fn latest_certificate(domain_id: u64) -> laravel::Result<Option<SslCertificate>> {
    SslCertificate::query()
        .filter(SslCertificate::domain_id.eq(domain_id))
        .order_by(SslCertificate::id.desc())
        .first()
        .await
}

fn has_active_certificate(certificate: &SslCertificate) -> bool {
    matches!(certificate.status.as_str(), "pending" | "issued" | "active")
}

/// Create the certificate record, link it to the domain, and queue issuance and deployment.
async fn request_certificate(user: &User, website: &Website, domain: &Domain) -> laravel::Result<SslCertificate> {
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
            website,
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
        Some(user),
        "ssl.issue_requested",
        &format!(
            "Requested a certificate for '{}' on website '{}'",
            domain.name, website.name
        ),
    )
    .await?;

    Ok(certificate)
}

/// Request a certificate for an active domain. The agent issues and deploys it later.
pub async fn issue(user: Authenticated<User>, Params(domain_id): Params<u64>) -> laravel::Result<Redirect> {
    let Some(domain) = Domain::query().filter(Domain::id.eq(domain_id)).first().await? else {
        return Err(laravel::abort(404));
    };

    let mut website = managed_website(&user, domain.website_id).await?;

    if domain.status != "active" {
        invalid!(domain => "Only an active domain can get a certificate.");
    }

    if let Some(existing) = latest_certificate(domain.id).await?
        && has_active_certificate(&existing)
    {
        return Err(laravel::abort_with(409, "This domain already has a certificate."));
    }

    let mut domain = domain;
    update!(domain { ssl_enabled: true }).await?;

    request_certificate(&user, &website, &domain).await?;
    hosting::sync_web_server(&mut website).await?;

    Ok(Redirect::to("/websites").with(
        "status",
        format!("Certificate issuance for {} was queued.", domain.name),
    ))
}

/// Enable SSL for an active domain. Reuses an existing active or pending certificate.
pub async fn enable(user: Authenticated<User>, Params(domain_id): Params<u64>) -> laravel::Result<Redirect> {
    let Some(domain) = Domain::query().filter(Domain::id.eq(domain_id)).first().await? else {
        return Err(laravel::abort(404));
    };

    let website = managed_website(&user, domain.website_id).await?;

    if domain.status != "active" {
        invalid!(domain => "Only an active domain can enable SSL.");
    }

    let existing = latest_certificate(domain.id).await?;

    let mut domain = domain;
    update!(domain { ssl_enabled: true }).await?;

    let status = match existing {
        Some(certificate) if has_active_certificate(&certificate) => {
            if certificate.status == "pending" {
                format!("Certificate issuance for {} is already pending.", domain.name)
            } else {
                format!("SSL is already active for {}.", domain.name)
            }
        }
        _ => {
            request_certificate(&user, &website, &domain).await?;
            format!(
                "SSL for {} was enabled and certificate issuance was queued.",
                domain.name
            )
        }
    };

    audit::record(
        Some(&user),
        "ssl.enabled",
        &format!("Enabled SSL for '{}' on website '{}'", domain.name, website.name),
    )
    .await?;

    Ok(Redirect::to("/websites").with("status", status))
}

async fn queue_renewal(
    user: &User,
    website: &mut Website,
    mut certificate: SslCertificate,
) -> laravel::Result<Redirect> {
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
            website,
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

    hosting::sync_web_server(website).await?;

    audit::record(
        Some(user),
        "ssl.renewal_requested",
        &format!(
            "Requested certificate renewal for '{}' on website '{}'",
            certificate.common_name, website.name
        ),
    )
    .await?;

    Ok(Redirect::to("/websites").with("status", format!("Renewal for {} was queued.", certificate.common_name)))
}

/// Request a renewal for an existing certificate.
pub async fn renew(user: Authenticated<User>, Params(certificate_id): Params<u64>) -> laravel::Result<Redirect> {
    let Some(certificate) = SslCertificate::query()
        .filter(SslCertificate::id.eq(certificate_id))
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    let mut website = managed_website(&user, certificate.website_id).await?;

    queue_renewal(&user, &mut website, certificate).await
}

/// Request a renewal for the latest certificate of an active domain.
pub async fn renew_domain(user: Authenticated<User>, Params(domain_id): Params<u64>) -> laravel::Result<Redirect> {
    let Some(domain) = Domain::query().filter(Domain::id.eq(domain_id)).first().await? else {
        return Err(laravel::abort(404));
    };

    let mut website = managed_website(&user, domain.website_id).await?;

    let Some(certificate) = latest_certificate(domain.id).await? else {
        invalid!(certificate => "This domain has no certificate to renew.");
    };

    queue_renewal(&user, &mut website, certificate).await
}

/// Queue deployment of an issued certificate to the website's server node.
pub async fn deploy(user: Authenticated<User>, Params(certificate_id): Params<u64>) -> laravel::Result<Redirect> {
    let Some(certificate) = SslCertificate::query()
        .filter(SslCertificate::id.eq(certificate_id))
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    let website = managed_website(&user, certificate.website_id).await?;

    let Some(domain) = Domain::query()
        .filter(Domain::id.eq(certificate.domain_id))
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    if domain.status != "active" {
        invalid!(certificate => "The domain of this certificate is not active.");
    }

    if !matches!(certificate.status.as_str(), "issued" | "active") {
        invalid!(certificate => "Only an issued certificate can be deployed.");
    }

    let Some(node_id) = website.node_id else {
        invalid!(certificate => "The website has no server node to deploy the certificate to.");
    };

    let mut domain = domain;
    update!(domain { ssl_enabled: true }).await?;

    create!(SslDeployment {
        ssl_certificate_id: certificate.id,
        node_id: Some(node_id),
        status: "pending",
        applied_at: None,
        message: Some("Waiting for the agent to deploy the certificate.".to_owned()),
    })
    .await?;

    hosting::queue_job(
        &website,
        "ssl.deploy",
        serde_json::json!({
            "certificate_id": certificate.id,
            "website_id": website.id,
            "domain_id": domain.id,
            "domain": domain.name,
            "common_name": certificate.common_name,
        }),
    )
    .await?;

    audit::record(
        Some(&user),
        "ssl.deploy_requested",
        &format!(
            "Requested deployment of certificate for '{}' on website '{}'",
            certificate.common_name, website.name
        ),
    )
    .await?;

    Ok(Redirect::to("/websites").with(
        "status",
        format!("Deployment for {} was queued.", certificate.common_name),
    ))
}
