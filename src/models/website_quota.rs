use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct WebsiteQuota {
    pub id: u64,
    pub website_id: u64,
    pub max_databases: i64,
    pub max_processes: i64,
    pub max_cron_jobs: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
