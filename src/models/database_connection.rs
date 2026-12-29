use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct DatabaseConnection {
    pub id: u64,
    pub database_id: u64,
    pub node_id: Option<u64>,
    pub host: Option<String>,
    pub port: Option<i32>,
    pub status: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
