use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct NodeMetric {
    pub id: u64,
    pub node_id: u64,
    pub cpu_percent: Option<i32>,
    pub memory_percent: Option<i32>,
    pub disk_percent: Option<i32>,
    pub load_1: Option<i32>,
    pub load_5: Option<i32>,
    pub load_15: Option<i32>,
    pub recorded_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
