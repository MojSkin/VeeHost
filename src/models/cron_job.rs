use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct CronJob {
    pub id: u64,
    pub website_id: u64,
    pub schedule: String,
    pub command: String,
    pub enabled: bool,
    pub last_run_at: Option<Timestamp>,
    pub last_status: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
