use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct NodeJobLog {
    pub id: u64,
    pub node_job_id: u64,
    pub level: String,
    pub message: String,
    pub created_at: Option<Timestamp>,
}
