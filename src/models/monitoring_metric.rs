use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct MonitoringMetric {
    pub id: u64,
    pub node_id: Option<u64>,
    pub website_id: Option<u64>,
    pub metric: String,
    pub value: i32,
    pub recorded_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
