use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct DnsCredential {
    pub id: u64,
    pub dns_provider_id: u64,
    pub name: Option<String>,
    pub secret_encrypted: Option<String>,
    pub status: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
