use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;
use crate::models::{Role, User};
use crate::support::access;

#[derive(Serialize)]
pub struct RoleRow {
    id: u64,
    name: String,
    label: String,
    description: Option<String>,
    is_system: bool,
    permissions: Vec<String>,
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    access::authorize(&user, "roles.view").await?;

    let roles = Role::query()
        .with(Role::permissions)
        .order_by(Role::id.asc())
        .get()
        .await?;

    let rows: Vec<RoleRow> = roles
        .iter()
        .map(|role| RoleRow {
            id: role.id,
            name: role.name.clone(),
            label: role.label.clone(),
            description: role.description.clone(),
            is_system: role.is_system,
            permissions: role.permissions.iter().map(|p| p.label.clone()).collect(),
        })
        .collect();

    Ok(inertia::render(
        "Admin/Roles",
        props! {
            roles => rows,
        },
    ))
}
