use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct DatabaseUser {
    pub id: u64,
    pub tenant_id: u64,
    pub database_id: Option<u64>,
    pub username: String,
    pub host: String,
    pub password_encrypted: Option<String>,
    pub status: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
