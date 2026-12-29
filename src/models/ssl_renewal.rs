use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct SslRenewal {
    pub id: u64,
    pub ssl_certificate_id: u64,
    pub status: String,
    pub attempted_at: Option<Timestamp>,
    pub message: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
