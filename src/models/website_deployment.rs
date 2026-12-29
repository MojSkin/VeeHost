use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct WebsiteDeployment {
    pub id: u64,
    pub website_id: u64,
    pub release_id: Option<u64>,
    pub method: String,
    pub status: String,
    pub source: Option<String>,
    pub log: Option<String>,
    pub started_at: Option<Timestamp>,
    pub finished_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
