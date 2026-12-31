use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::str;
use laravel::time::{Timestamp, ToSpan};
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{Node, NodeJob, User};
use crate::support::{access, audit, permissions};

#[laravel::input]
#[validate(authenticated)]
pub struct QueueJob {
    #[validate(required)]
    node_id: u64,
    #[validate(max_length(20))]
    kind: Option<String>,
    delay_minutes: Option<i64>,
}

#[derive(Serialize)]
pub struct JobRow {
    pub id: u64,
    pub node_id: u64,
    pub node_name: Option<String>,
    pub kind: String,
    pub status: String,
    pub attempts: u32,
    pub max_attempts: u32,
    pub available_at: Option<String>,
    pub completed_at: Option<String>,
    pub error: Option<String>,
    pub output: Option<String>,
    pub created_at: String,
}

#[derive(Serialize)]
pub struct NodeOption {
    pub id: u64,
    pub name: String,
    pub status: String,
}

/// Remote operations an administrator can queue directly on a node.
pub const ADMIN_JOB_KINDS: &[&str] = &["noop.ping"];

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    access::authorize(&user, permissions::NODES_VIEW).await?;

    let nodes = Node::query().order_by(Node::name.asc()).get().await?;
    let jobs = NodeJob::query()
        .order_by(NodeJob::id.desc())
        .limit(100)
        .get()
        .await?;

    let rows: Vec<JobRow> = jobs
        .into_iter()
        .map(|job| JobRow {
            id: job.id,
            node_id: job.node_id,
            node_name: nodes
                .iter()
                .find(|node| node.id == job.node_id)
                .map(|node| node.name.clone()),
            kind: job.kind,
            status: job.status,
            attempts: job.attempts,
            max_attempts: job.max_attempts,
            available_at: job.available_at.map(|value| value.to_string()),
            completed_at: job.completed_at.map(|value| value.to_string()),
            error: job.error,
            output: job.output,
            created_at: job.created_at.to_string(),
        })
        .collect();

    let node_options: Vec<NodeOption> = nodes
        .into_iter()
        .map(|node| NodeOption {
            id: node.id,
            name: node.name,
            status: node.status,
        })
        .collect();

    Ok(inertia::render(
        "Admin/NodeJobs",
        props! {
            jobs => rows,
            nodes => node_options,
            jobKinds => ADMIN_JOB_KINDS,
            canManage => access::has_permission(&user, permissions::NODES_MANAGE).await?,
        },
    ))
}

pub async fn store(user: Authenticated<User>, Valid(form): Valid<QueueJob>) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::NODES_MANAGE).await?;

    let Some(node) = Node::query().filter(Node::id.eq(form.node_id)).first().await? else {
        invalid!(node_id => "The selected node does not exist.");
    };

    let kind = form
        .kind
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("noop.ping");
    if !ADMIN_JOB_KINDS.contains(&kind) {
        invalid!(kind => "This remote operation is not allowed.");
    }

    let delay = form.delay_minutes.unwrap_or(0);
    if !(0..=1440).contains(&delay) {
        invalid!(delay_minutes => "The delay must be between 0 and 1440 minutes.");
    }
    let now: Timestamp = laravel::now().into();
    let available_at = if delay > 0 {
        Some(now + ToSpan::minutes(delay))
    } else {
        None
    };

    let job = create!(NodeJob {
        node_id: node.id,
        kind,
        payload: Some("{}".to_owned()),
        output: None,
        error: None,
        idempotency_key: Some(format!("admin-{}-{}", kind, str::random(12))),
        signature: None,
        status: "pending",
        max_attempts: 3,
        available_at,
        completed_at: None,
    })
    .await?;

    audit::record(
        Some(&user),
        "nodes.job_queued",
        &format!("Queued {} on node '{}' (job {})", kind, node.name, job.id),
    )
    .await?;

    let message = if delay > 0 {
        format!("{} was scheduled on {} in {} minutes.", kind, node.name, delay)
    } else {
        format!("{} was queued on {}.", kind, node.name)
    };
    Ok(Redirect::to("/admin/node-jobs").with("status", message))
}

pub async fn retry(user: Authenticated<User>, Params(job_id): Params<u64>) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::NODES_MANAGE).await?;

    let Some(mut job) = NodeJob::query().filter(NodeJob::id.eq(job_id)).first().await? else {
        return Err(laravel::abort(404));
    };
    if job.status != "failed" {
        return Err(laravel::abort_with(422, "Only failed jobs can be retried."));
    }

    let kind = job.kind.clone();
    update!(job {
        status: "pending",
        attempts: 0,
        available_at: None::<Timestamp>,
        completed_at: None::<Timestamp>,
        error: None::<String>,
        output: None::<String>,
        signature: None::<String>,
        idempotency_key: Some(format!("retry-{}-{}", kind, str::random(12))),
    })
    .await?;

    audit::record(
        Some(&user),
        "nodes.job_retried",
        &format!("Retried node job {} ({})", job.id, kind),
    )
    .await?;

    Ok(Redirect::to("/admin/node-jobs").with("status", format!("Job {} was queued again.", job.id)))
}
