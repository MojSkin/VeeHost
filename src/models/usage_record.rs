use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct UsageRecord {
    pub id: u64,
    pub tenant_id: u64,
    pub metric: String,
    pub value: i64,
    pub recorded_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
