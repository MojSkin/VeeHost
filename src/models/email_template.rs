use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct EmailTemplate {
    pub id: u64,
    pub notification_type: String,
    pub locale: String,
    pub subject: String,
    pub body: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
