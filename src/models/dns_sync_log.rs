use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct DnsSyncLog {
    pub id: u64,
    pub dns_zone_id: u64,
    pub status: String,
    pub message: Option<String>,
    pub synced_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
