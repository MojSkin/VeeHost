use laravel::hash;
use laravel::model::update;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::models::{Node, NodeJob};

#[laravel::input]
#[validate(anyone)]
pub struct NodeCredentials {
    #[validate(required, max_length(255))]
    node: String,
    #[validate(required, max_length(255))]
    token: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct NodeHeartbeat {
    #[validate(required, max_length(255))]
    node: String,
    #[validate(required, max_length(255))]
    token: String,
    hostname: Option<String>,
    ip_address: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct JobResult {
    #[validate(required, max_length(255))]
    node: String,
    #[validate(required, max_length(255))]
    token: String,
    #[validate(required)]
    job_id: u64,
    #[validate(required, one_of(["completed", "failed"]))]
    status: String,
    output: Option<String>,
}

async fn authenticate(name: &str, token: &str) -> laravel::Result<Node> {
    let node = Node::query().filter(Node::name.eq(name)).first().await?;

    let Some(node) = node else {
        return Err(laravel::abort_with(401, "Invalid node credentials."));
    };

    match node.token_hash.as_deref() {
        Some(stored) if hash::check(token, stored).await => Ok(node),
        _ => Err(laravel::abort_with(401, "Invalid node credentials.")),
    }
}

pub async fn heartbeat(Valid(form): Valid<NodeHeartbeat>) -> laravel::Result<Json<Value>> {
    let mut node = authenticate(&form.node, &form.token).await?;
    let hostname = form.hostname.or_else(|| node.hostname.clone());
    let ip_address = form.ip_address.or_else(|| node.ip_address.clone());

    update!(node {
        status: "online",
        last_seen_at: laravel::now(),
        hostname,
        ip_address,
    })
    .await?;

    Ok(Json(json!({ "node": node.name, "status": "online" })))
}

pub async fn claim_job(Valid(form): Valid<NodeCredentials>) -> laravel::Result<Json<Value>> {
    let node = authenticate(&form.node, &form.token).await?;

    let next = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id) & NodeJob::status.eq("pending"))
        .order_by(NodeJob::id.asc())
        .first()
        .await?;

    let Some(mut job) = next else {
        return Ok(Json(json!({ "job": null })));
    };

    let attempts = job.attempts + 1;
    let id = job.id;
    let kind = job.kind.clone();
    let payload = job.payload.clone();

    update!(job {
        status: "running",
        attempts,
    })
    .await?;

    Ok(Json(json!({
        "job": {
            "id": id,
            "kind": kind,
            "payload": payload,
            "attempts": attempts,
        }
    })))
}

pub async fn complete_job(Valid(form): Valid<JobResult>) -> laravel::Result<Json<Value>> {
    let node = authenticate(&form.node, &form.token).await?;

    let job = NodeJob::query()
        .filter(NodeJob::id.eq(form.job_id) & NodeJob::node_id.eq(node.id))
        .first()
        .await?;

    let Some(mut job) = job else {
        return Err(laravel::abort_with(404, "This node has no such job."));
    };

    let status = form.status.clone();
    let output = form.output.clone();

    update!(job {
        status,
        output,
        completed_at: laravel::now(),
    })
    .await?;

    Ok(Json(
        json!({ "ok": true, "job_id": form.job_id, "status": form.status }),
    ))
}
