use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::str;
use serde::Serialize;

use crate::models::{Node, NodeCredential, NodeMetric, User};
use crate::support::{access, audit, permissions};

#[derive(Serialize)]
pub struct NodeRow {
    pub id: u64,
    pub name: String,
    pub hostname: Option<String>,
    pub ip_address: Option<String>,
    pub status: String,
    pub last_seen_at: Option<String>,
    pub cpu_percent: Option<i32>,
    pub memory_percent: Option<i32>,
    pub disk_percent: Option<i32>,
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    access::authorize(&user, permissions::NODES_VIEW).await?;

    let nodes = Node::query().order_by(Node::name.asc()).get().await?;

    let mut rows = Vec::with_capacity(nodes.len());
    for node in nodes {
        let latest = NodeMetric::query()
            .filter(NodeMetric::node_id.eq(node.id))
            .order_by(NodeMetric::recorded_at.desc())
            .first()
            .await?;

        rows.push(NodeRow {
            id: node.id,
            name: node.name.clone(),
            hostname: node.hostname.clone(),
            ip_address: node.ip_address.clone(),
            status: node.status.clone(),
            last_seen_at: node.last_seen_at.map(|value| value.to_string()),
            cpu_percent: latest.as_ref().and_then(|metric| metric.cpu_percent),
            memory_percent: latest.as_ref().and_then(|metric| metric.memory_percent),
            disk_percent: latest.as_ref().and_then(|metric| metric.disk_percent),
        });
    }

    Ok(inertia::render("Admin/Nodes", props! { nodes => rows }))
}

pub async fn rotate(user: Authenticated<User>, Params(name): Params<String>) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::NODES_MANAGE).await?;

    let Some(node) = Node::query().filter(Node::name.eq(&name)).first().await? else {
        return Err(laravel::abort(404));
    };

    let credentials = NodeCredential::query()
        .filter(NodeCredential::node_id.eq(node.id) & NodeCredential::status.eq("active"))
        .get()
        .await?;

    for mut credential in credentials {
        update!(credential {
            status: "revoked",
            revoked_at: Some(laravel::now()),
        })
        .await?;
    }

    let token = str::random(48);
    let token_hash = laravel::hash::make(&token).await?;

    create!(NodeCredential {
        node_id: node.id,
        kind: "bootstrap_token",
        name: Some("Bootstrap token".to_owned()),
        secret_hash: Some(token_hash.as_str().to_owned()),
        public_key: None,
        fingerprint: None,
        status: "active",
        expires_at: None,
        revoked_at: None,
        last_used_at: None,
    })
    .await?;

    audit::record(
        Some(&user),
        "nodes.credentials_rotated",
        &format!("Credentials rotated for node '{}'", node.name),
    )
    .await?;

    Ok(Redirect::to("/admin/nodes").with("status", format!("New bootstrap token for {}: {}", node.name, token)))
}

pub async fn revoke(user: Authenticated<User>, Params(name): Params<String>) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::NODES_MANAGE).await?;

    let Some(node) = Node::query().filter(Node::name.eq(&name)).first().await? else {
        return Err(laravel::abort(404));
    };

    let credentials = NodeCredential::query()
        .filter(NodeCredential::node_id.eq(node.id) & NodeCredential::status.eq("active"))
        .get()
        .await?;

    for mut credential in credentials {
        update!(credential {
            status: "revoked",
            revoked_at: Some(laravel::now()),
        })
        .await?;
    }

    audit::record(
        Some(&user),
        "nodes.credentials_revoked",
        &format!("Credentials revoked for node '{}'", node.name),
    )
    .await?;

    Ok(Redirect::to("/admin/nodes").with("status", format!("Credentials revoked for {}.", node.name)))
}
