use laravel::model::update;
use laravel::time::{Dates, ToSpan};

use crate::models::{SslCertificate, SslDeployment, SslRenewal};

const CERTIFICATE_LIFETIME_DAYS: i64 = 90;
const MAX_MESSAGE_CHARS: usize = 500;

fn certificate_id(payload: Option<&str>) -> Option<u64> {
    let raw = payload?;
    let value: serde_json::Value = serde_json::from_str(raw).ok()?;
    value.get("certificate_id")?.as_u64()
}

fn clipped(message: Option<&str>) -> Option<String> {
    message.map(|value| value.chars().take(MAX_MESSAGE_CHARS).collect())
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
    } else if retry {
        update!(certificate { status: "pending" }).await?;
    } else {
        update!(certificate { status: "failed" }).await?;
    }

    Ok(())
}
