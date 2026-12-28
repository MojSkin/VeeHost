use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct NodeJob {
    pub id: u64,
    pub node_id: u64,
    pub kind: String,
    pub payload: Option<String>,
    pub output: Option<String>,
    pub error: Option<String>,
    pub idempotency_key: Option<String>,
    pub signature: Option<String>,
    pub status: String,
    #[default]
    pub attempts: u32,
    pub max_attempts: u32,
    pub available_at: Option<Timestamp>,
    pub completed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
