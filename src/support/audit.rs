use laravel::model::create;

use crate::models::{AuditLog, User};

/// Store an audit entry. The actor's name and email are copied so the record stays readable
/// after the account is renamed or deleted.
pub async fn record(actor: Option<&User>, action: &str, description: &str) -> laravel::Result<()> {
    create!(AuditLog {
        user_id: actor.map(|user| user.id),
        actor_name: actor.map(|user| user.name.clone()),
        actor_email: actor.map(|user| user.email.clone()),
        action,
        description: Some(description.to_owned()),
        ..
    })
    .await?;

    Ok(())
}
