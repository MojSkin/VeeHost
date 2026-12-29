use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct SslDeployment {
    pub id: u64,
    pub ssl_certificate_id: u64,
    pub node_id: Option<u64>,
    pub status: String,
    pub applied_at: Option<Timestamp>,
    pub message: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
