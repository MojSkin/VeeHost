use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct WebsiteEnvironmentVariable {
    pub id: u64,
    pub website_id: u64,
    pub key: String,
    pub value: Option<String>,
    pub is_secret: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
