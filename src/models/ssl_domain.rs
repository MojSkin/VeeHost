use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct SslDomain {
    pub id: u64,
    pub ssl_certificate_id: u64,
    pub domain_id: u64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
