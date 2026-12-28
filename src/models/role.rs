use laravel::model::{BelongsToMany, model};
use laravel::time::Timestamp;

use crate::models::Permission;

#[model]
pub struct Role {
    pub id: u64,
    pub name: String,
    pub label: String,
    pub description: Option<String>,
    #[default]
    pub is_system: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to_many(
        table = "role_permissions",
        foreign_join_key = "role_id",
        related_join_key = "permission_id"
    )]
    pub permissions: BelongsToMany<Permission>,
}
