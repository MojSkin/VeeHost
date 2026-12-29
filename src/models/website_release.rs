use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct WebsiteRelease {
    pub id: u64,
    pub website_id: u64,
    pub version: String,
    pub path: String,
    pub commit_hash: Option<String>,
    pub status: String,
    pub deployed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
