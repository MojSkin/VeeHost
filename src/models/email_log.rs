use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct EmailLog {
    pub id: u64,
    pub to_email: String,
    pub to_name: Option<String>,
    pub subject: String,
    pub body: String,
    pub status: String,
    pub error: Option<String>,
    pub sent_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
