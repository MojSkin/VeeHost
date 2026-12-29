use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct WebsiteLog {
    pub id: u64,
    pub website_id: u64,
    pub level: String,
    pub source: Option<String>,
    pub message: String,
    pub created_at: Option<Timestamp>,
}
