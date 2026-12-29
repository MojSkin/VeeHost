use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct DatabasePermission {
    pub id: u64,
    pub database_id: u64,
    pub database_user_id: u64,
    pub privilege: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
