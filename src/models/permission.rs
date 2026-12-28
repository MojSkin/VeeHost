use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Permission {
    pub id: u64,
    pub name: String,
    pub label: String,
    pub group_name: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
