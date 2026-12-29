use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct WebsiteHealthCheck {
    pub id: u64,
    pub website_id: u64,
    pub url: String,
    pub status_code: Option<i32>,
    pub ok: bool,
    pub response_ms: Option<i32>,
    pub message: Option<String>,
    pub checked_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
