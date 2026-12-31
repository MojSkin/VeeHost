use laravel::time::Timestamp;

use crate::models::{Node, NodeMetric};

/// True when a pending node job is due to run at `now`.
pub fn job_ready(status: &str, available_at: Option<Timestamp>, now: Timestamp) -> bool {
    status == "pending" && available_at.is_none_or(|available_at| available_at <= now)
}

/// Pick the online node with the lowest latest resource load.
pub async fn choose_node() -> laravel::Result<Option<u64>> {
    let nodes = Node::query()
        .filter(Node::status.eq("online"))
        .order_by(Node::id.asc())
        .get()
        .await?;

    let mut best: Option<(u64, i32)> = None;
    for node in nodes {
        let metric = NodeMetric::query()
            .filter(NodeMetric::node_id.eq(node.id))
            .order_by(NodeMetric::recorded_at.desc())
            .first()
            .await?;
        let score = metric
            .map(|metric| {
                [metric.cpu_percent, metric.memory_percent, metric.disk_percent]
                    .iter()
                    .filter_map(|value| *value)
                    .max()
                    .unwrap_or(0)
            })
            .unwrap_or(0);

        if best.is_none_or(|(_, current)| score < current) {
            best = Some((node.id, score));
        }
    }

    Ok(best.map(|(node_id, _)| node_id))
}
