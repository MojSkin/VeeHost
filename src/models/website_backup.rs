use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "backups")]
pub struct WebsiteBackup {
    pub id: u64,
    pub website_id: u64,
    pub name: String,
    pub file_path: String,
    pub size_bytes: Option<i64>,
    pub checksum: Option<String>,
    pub encrypted: bool,
    pub status: String,
    pub restored_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
