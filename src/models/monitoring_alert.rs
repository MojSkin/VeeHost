use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct MonitoringAlert {
    pub id: u64,
    pub node_id: Option<u64>,
    pub website_id: Option<u64>,
    pub metric: String,
    pub severity: String,
    pub message: String,
    pub value: i32,
    pub threshold: i32,
    pub status: String,
    pub triggered_at: Timestamp,
    pub resolved_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
