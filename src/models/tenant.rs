use laravel::model::{BelongsToMany, model};
use laravel::time::Timestamp;

use crate::models::User;

#[model]
pub struct Tenant {
    pub id: u64,
    pub name: String,
    pub slug: String,
    pub owner_id: Option<u64>,
    pub parent_id: Option<u64>,
    pub status: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to_many(table = "tenant_user", foreign_join_key = "tenant_id", related_join_key = "user_id")]
    pub users: BelongsToMany<User>,
}
