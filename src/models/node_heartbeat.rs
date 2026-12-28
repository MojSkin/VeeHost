use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct NodeHeartbeat {
    pub id: u64,
    pub node_id: u64,
    pub agent_version: String,
    pub protocol_version: i32,
    pub status: String,
    pub metadata: Option<String>,
    pub received_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
