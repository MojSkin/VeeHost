use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Subscription {
    pub id: u64,
    pub tenant_id: u64,
    pub plan_id: u64,
    pub status: String,
    pub starts_at: Timestamp,
    pub ends_at: Option<Timestamp>,
    pub price_cents: i64,
    pub currency: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
