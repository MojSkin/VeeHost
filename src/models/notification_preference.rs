use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct NotificationPreference {
    pub id: u64,
    pub user_id: u64,
    pub notification_type: String,
    pub email_enabled: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
