use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Notification {
    pub id: u64,
    pub user_id: u64,
    pub notification_type: String,
    pub title: String,
    pub body: String,
    pub level: String,
    pub action_url: Option<String>,
    pub read_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
