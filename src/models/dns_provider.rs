use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct DnsProvider {
    pub id: u64,
    pub name: String,
    pub driver: String,
    pub endpoint: Option<String>,
    pub status: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
