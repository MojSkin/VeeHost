use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct WebsiteEnvironment {
    pub id: u64,
    pub website_id: u64,
    pub name: String,
    pub branch: Option<String>,
    pub document_root: Option<String>,
    pub status: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
