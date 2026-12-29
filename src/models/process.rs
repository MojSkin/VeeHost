use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Process {
    pub id: u64,
    pub website_id: u64,
    pub command: String,
    pub status: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
