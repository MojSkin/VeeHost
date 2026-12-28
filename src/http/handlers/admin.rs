use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{AdminPolicy, Role, User};
use crate::support::access;

pub async fn dashboard(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(AdminPolicy::access, ()).await?;

    let users_count = User::query().count().await?;
    let roles_count = Role::query().count().await?;

    Ok(inertia::render(
        "Admin/Dashboard",
        props! {
            metrics => json!({ "users": users_count, "roles": roles_count }),
            permissions => access::permissions_for(&user).await?,
        },
    ))
}
