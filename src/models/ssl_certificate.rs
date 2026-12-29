use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct SslCertificate {
    pub id: u64,
    pub website_id: u64,
    pub domain_id: u64,
    pub common_name: String,
    pub provider: String,
    pub status: String,
    pub auto_renew: bool,
    pub issued_at: Option<Timestamp>,
    pub expires_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
