use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Invoice {
    pub id: u64,
    pub tenant_id: u64,
    pub subscription_id: Option<u64>,
    pub number: String,
    pub amount_cents: i64,
    pub currency: String,
    pub status: String,
    pub issued_at: Timestamp,
    pub due_at: Option<Timestamp>,
    pub paid_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
