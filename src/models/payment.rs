use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Payment {
    pub id: u64,
    pub invoice_id: u64,
    pub amount_cents: i64,
    pub method: String,
    pub status: String,
    pub reference: Option<String>,
    pub paid_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
