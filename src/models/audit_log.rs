use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct AuditLog {
    pub id: u64,
    pub user_id: Option<u64>,
    pub actor_name: Option<String>,
    pub actor_email: Option<String>,
    pub action: String,
    pub description: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
