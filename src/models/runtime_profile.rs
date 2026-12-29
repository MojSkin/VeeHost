use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct RuntimeProfile {
    pub id: u64,
    pub name: String,
    pub kind: String,
    pub version: Option<String>,
    pub status: String,
    pub supported: bool,
    pub capabilities: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
