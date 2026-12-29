use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct DatabaseBackupSchedule {
    pub id: u64,
    pub database_id: u64,
    pub frequency: String,
    pub retention: i32,
    pub enabled: bool,
    pub next_run_at: Option<Timestamp>,
    pub last_run_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
