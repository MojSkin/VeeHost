use laravel::model::{create, update};
use laravel::time::{Dates, Timestamp, ToSpan};

use crate::models::{Domain, SslCertificate, SslDeployment, SslRenewal, Website};
use crate::support::hosting;

const CERTIFICATE_LIFETIME_DAYS: i64 = 90;
const MAX_MESSAGE_CHARS: usize = 500;
pub const RENEWAL_WINDOW_DAYS: i64 = 14;

fn certificate_id(payload: Option<&str>) -> Option<u64> {
    let raw = payload?;
    let value: serde_json::Value = serde_json::from_str(raw).ok()?;
    value.get("certificate_id")?.as_u64()
}

fn clipped(message: Option<&str>) -> Option<String> {
    message.map(|value| value.chars().take(MAX_MESSAGE_CHARS).collect())
}

/// Queue renewals and deployment follow-up jobs for certificates that expire soon.
pub async fn automate_renewals() -> laravel::Result<usize> {
    let now: Timestamp = laravel::now().into();
    let threshold: Timestamp = now + ToSpan::hours(RENEWAL_WINDOW_DAYS * 24);

    let certificates = SslCertificate::query()
        .filter(SslCertificate::auto_renew.eq(true))
        .order_by(SslCertificate::id.asc())
        .get()
        .await?;

    let mut queued = 0;
    for certificate in certificates {
        if !matches!(certificate.status.as_str(), "issued" | "active") {
            continue;
        }
        let Some(expires_at) = certificate.expires_at else {
            continue;
        };
        if expires_at > threshold {
            continue;
        }

        let Some(mut website) = Website::query()
            .filter(Website::id.eq(certificate.website_id))
            .first()
            .await?
        else {
            continue;
        };
        if website.node_id.is_none() {
            continue;
        }

        let Some(domain) = Domain::query()
            .filter(Domain::id.eq(certificate.domain_id))
            .first()
            .await?
        else {
            continue;
        };
        if domain.status != "active" {
            continue;
        }

        let pending = SslRenewal::query()
            .filter(
                SslRenewal::ssl_certificate_id.eq(certificate.id) & SslRenewal::status.eq("pending"),
            )
            .first()
            .await?;
        if pending.is_some() {
            continue;
        }

        let certificate_id = certificate.id;
        let website_id = website.id;
        let domain_id = domain.id;
        let domain_name = certificate.common_name.clone();

        create!(SslRenewal {
            ssl_certificate_id: certificate_id,
            status: "pending",
            attempted_at: None,
            message: None,
        })
        .await?;

        let mut certificate = certificate;
        update!(certificate { status: "pending" }).await?;

        hosting::queue_job(
            &website,
            "ssl.renew",
            serde_json::json!({
                "certificate_id": certificate_id,
                "website_id": website_id,
                "domain_id": domain_id,
                "domain": domain_name,
            }),
        )
        .await?;
        hosting::sync_web_server(&mut website).await?;

        queued += 1;
    }

    Ok(queued)
}

/// After an SSL node job finishes, sync the certificate, deployment and renewal status.
pub async fn apply_job_result(
    kind: &str,
    payload: Option<&str>,
    succeeded: bool,
    retry: bool,
    output: Option<&str>,
    error: Option<&str>,
) -> laravel::Result<()> {
    if kind == "ssl.deploy" {
        return apply_deploy_result(payload, succeeded, retry, output, error).await;
    }

    if !matches!(kind, "ssl.issue" | "ssl.renew") {
        return Ok(());
    }

    let Some(certificate_id) = certificate_id(payload) else {
        return Ok(());
    };

    let Some(mut certificate) = SslCertificate::query()
        .filter(SslCertificate::id.eq(certificate_id))
        .first()
        .await?
    else {
        return Ok(());
    };

    let website_id = certificate.website_id;
    let domain_id = certificate.domain_id;
    let common_name = certificate.common_name.clone();

    let now = laravel::now();
    let expires_at = now.plus(CERTIFICATE_LIFETIME_DAYS.days());
    let note = clipped(if succeeded { output } else { error });

    if kind == "ssl.issue"
        && let Some(mut deployment) = SslDeployment::query()
            .filter(SslDeployment::ssl_certificate_id.eq(certificate.id))
            .order_by(SslDeployment::id.desc())
            .first()
            .await?
    {
        if succeeded {
            update!(deployment {
                status: "completed",
                applied_at: Some(now.clone()),
                message: note.as_deref(),
            })
            .await?;
        } else if retry {
            update!(deployment {
                status: "pending",
                message: note.as_deref(),
            })
            .await?;
        } else {
            update!(deployment {
                status: "failed",
                applied_at: None::<laravel::time::Timestamp>,
                message: note.as_deref(),
            })
            .await?;
        }
    }

    if kind == "ssl.renew"
        && let Some(mut renewal) = SslRenewal::query()
            .filter(SslRenewal::ssl_certificate_id.eq(certificate.id))
            .order_by(SslRenewal::id.desc())
            .first()
            .await?
    {
        if succeeded {
            update!(renewal {
                status: "completed",
                attempted_at: Some(now.clone()),
                message: note.as_deref(),
            })
            .await?;
        } else if retry {
            update!(renewal {
                status: "pending",
                attempted_at: Some(now.clone()),
                message: note.as_deref(),
            })
            .await?;
        } else {
            update!(renewal {
                status: "failed",
                attempted_at: Some(now.clone()),
                message: note.as_deref(),
            })
            .await?;
        }
    }

    if succeeded {
        update!(certificate {
            status: "issued",
            issued_at: Some(now),
            expires_at: Some(expires_at),
        })
        .await?;

        if kind == "ssl.renew" {
            queue_deployment(certificate_id, website_id, domain_id, &common_name).await?;
        }
    } else if retry {
        update!(certificate { status: "pending" }).await?;
    } else {
        update!(certificate { status: "failed" }).await?;
    }

    Ok(())
}

async fn queue_deployment(
    certificate_id: u64,
    website_id: u64,
    domain_id: u64,
    common_name: &str,
) -> laravel::Result<()> {
    let Some(website) = Website::query().filter(Website::id.eq(website_id)).first().await? else {
        return Ok(());
    };
    let Some(node_id) = website.node_id else {
        return Ok(());
    };

    let existing = SslDeployment::query()
        .filter(SslDeployment::ssl_certificate_id.eq(certificate_id) & SslDeployment::status.eq("pending"))
        .first()
        .await?;
    if existing.is_none() {
        create!(SslDeployment {
            ssl_certificate_id: certificate_id,
            node_id: Some(node_id),
            status: "pending",
            applied_at: None,
            message: Some("Waiting for the agent to deploy the renewed certificate.".to_owned()),
        })
        .await?;
    }

    hosting::queue_job(
        &website,
        "ssl.deploy",
        serde_json::json!({
            "certificate_id": certificate_id,
            "website_id": website_id,
            "domain_id": domain_id,
            "domain": common_name,
            "common_name": common_name,
        }),
    )
    .await?;

    Ok(())
}

async fn apply_deploy_result(
    payload: Option<&str>,
    succeeded: bool,
    retry: bool,
    output: Option<&str>,
    error: Option<&str>,
) -> laravel::Result<()> {
    let Some(certificate_id) = certificate_id(payload) else {
        return Ok(());
    };
    let Some(mut certificate) = SslCertificate::query()
        .filter(SslCertificate::id.eq(certificate_id))
        .first()
        .await?
    else {
        return Ok(());
    };

    let now = laravel::now();
    let note = clipped(if succeeded { output } else { error });

    if let Some(mut deployment) = SslDeployment::query()
        .filter(SslDeployment::ssl_certificate_id.eq(certificate.id))
        .order_by(SslDeployment::id.desc())
        .first()
        .await?
    {
        if succeeded {
            update!(deployment {
                status: "completed",
                applied_at: Some(now.clone()),
                message: note.as_deref(),
            })
            .await?;
        } else if retry {
            update!(deployment {
                status: "pending",
                message: note.as_deref(),
            })
            .await?;
        } else {
            update!(deployment {
                status: "failed",
                applied_at: None::<laravel::time::Timestamp>,
                message: note.as_deref(),
            })
            .await?;
        }
    }

    if succeeded {
        update!(certificate { status: "active" }).await?;
    }

    Ok(())
}
