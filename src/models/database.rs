use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Database {
    pub id: u64,
    pub tenant_id: u64,
    pub website_id: Option<u64>,
    pub name: String,
    pub engine: String,
    pub charset: Option<String>,
    pub path: Option<String>,
    pub status: String,
    pub size_bytes: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
