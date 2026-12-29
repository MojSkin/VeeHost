use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Plan {
    pub id: u64,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub price_cents: i64,
    pub currency: String,
    pub billing_cycle: String,
    pub status: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
