use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct WebsiteWebServerConfig {
    pub id: u64,
    pub website_id: u64,
    pub engine: String,
    pub version: u32,
    pub status: String,
    pub config: String,
    pub checksum: Option<String>,
    pub applied_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
