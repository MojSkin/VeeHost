use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct DatabaseBackup {
    pub id: u64,
    pub database_id: u64,
    pub node_id: Option<u64>,
    pub file_path: String,
    pub size_bytes: Option<i64>,
    pub status: String,
    pub started_at: Option<Timestamp>,
    pub finished_at: Option<Timestamp>,
    pub restored_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
