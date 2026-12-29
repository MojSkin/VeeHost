use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{AdminPolicy, AuditLog, Database, Node, Role, User, Website};
use crate::support::access;

pub async fn dashboard(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(AdminPolicy::access, ()).await?;

    let users_count = User::query().count().await?;
    let roles_count = Role::query().count().await?;
    let websites_count = Website::query().count().await?;
    let databases_count = Database::query().count().await?;
    let nodes_count = Node::query().count().await?;
    let online_nodes_count = Node::query().filter(Node::status.eq("online")).count().await?;
    let audit_logs_count = AuditLog::query().count().await?;

    Ok(inertia::render(
        "Admin/Dashboard",
        props! {
            metrics => json!({
                "users": users_count,
                "roles": roles_count,
                "websites": websites_count,
                "databases": databases_count,
                "nodes": nodes_count,
                "online_nodes": online_nodes_count,
                "audit_logs": audit_logs_count,
            }),
            permissions => access::permissions_for(&user).await?,
        },
    ))
}
