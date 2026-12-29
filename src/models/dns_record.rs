use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct DnsRecord {
    pub id: u64,
    pub dns_zone_id: u64,
    pub name: String,
    #[column("type")]
    pub record_type: String,
    pub content: String,
    pub ttl: i32,
    pub priority: Option<i32>,
    pub status: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
