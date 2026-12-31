use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct DnsZone {
    pub id: u64,
    pub domain_id: u64,
    pub dns_provider_id: Option<u64>,
    pub name: String,
    pub status: String,
    pub managed_rrsets: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
