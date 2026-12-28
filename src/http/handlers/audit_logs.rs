use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::json;

use crate::models::{AuditLog, User};
use crate::support::{access, permissions};

const PER_PAGE: u64 = 30;

#[derive(Serialize)]
pub struct AuditLogRow {
    id: u64,
    action: String,
    description: Option<String>,
    actor_name: Option<String>,
    actor_email: Option<String>,
    created_at: Timestamp,
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    access::authorize(&user, permissions::AUDIT_VIEW).await?;

    let logs = AuditLog::query()
        .order_by(AuditLog::id.desc())
        .paginate(PER_PAGE)
        .await?;

    let total = logs.total();
    let current_page = logs.current_page();
    let last_page = logs.last_page().max(1);
    let from = (total > 0).then(|| current_page.saturating_sub(1) * PER_PAGE + 1);
    let to = (total > 0).then(|| (current_page * PER_PAGE).min(total));

    let rows: Vec<AuditLogRow> = logs
        .items()
        .iter()
        .map(|log| AuditLogRow {
            id: log.id,
            action: log.action.clone(),
            description: log.description.clone(),
            actor_name: log.actor_name.clone(),
            actor_email: log.actor_email.clone(),
            created_at: log.created_at,
        })
        .collect();

    Ok(inertia::render(
        "Admin/AuditLogs",
        props! {
            logs => rows,
            pagination => json!({
                "currentPage": current_page,
                "lastPage": last_page,
                "perPage": PER_PAGE,
                "total": total,
                "from": from,
                "to": to,
            }),
        },
    ))
}
