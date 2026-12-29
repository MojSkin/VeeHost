use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{Permission, Role, User};
use crate::support::{access, audit, permissions};

#[derive(Serialize)]
pub struct RoleRow {
    pub id: u64,
    pub name: String,
    pub label: String,
    pub description: Option<String>,
    pub is_system: bool,
    pub permissions: Vec<String>,
}

#[derive(Serialize)]
pub struct PermissionOption {
    pub name: String,
    pub label: String,
    pub group_name: String,
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    access::authorize(&user, permissions::ROLES_VIEW).await?;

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
            permissions: role.permissions.iter().map(|p| p.name.clone()).collect(),
        })
        .collect();

    let permission_rows = Permission::query()
        .order_by(Permission::group_name.asc())
        .order_by(Permission::name.asc())
        .get()
        .await?;

    let permission_options: Vec<PermissionOption> = permission_rows
        .iter()
        .map(|permission| PermissionOption {
            name: permission.name.clone(),
            label: permission.label.clone(),
            group_name: permission.group_name.clone(),
        })
        .collect();

    let can_manage = access::has_permission(&user, permissions::ROLES_MANAGE).await?;

    Ok(inertia::render(
        "Admin/Roles",
        props! {
            roles => rows,
            permissions => permission_options,
            canManage => can_manage,
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct SaveRole {
    #[validate(required, max_length(50))]
    pub name: String,
    #[validate(required, max_length(100))]
    pub label: String,
    #[validate(max_length(500))]
    pub description: Option<String>,
    pub permissions: Vec<String>,
}

fn normalized_name(value: &str) -> String {
    value.trim().to_lowercase()
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 50
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

async fn validate_permissions(names: &[String]) -> laravel::Result<Vec<u64>> {
    let available = Permission::query().get().await?;
    let mut ids = Vec::new();
    for name in names {
        let Some(permission) = available.iter().find(|p| p.name == *name) else {
            invalid!(permissions => "One or more selected permissions do not exist.");
        };
        ids.push(permission.id);
    }
    ids.sort();
    ids.dedup();
    Ok(ids)
}

async fn validate_name_unique(name: &str, ignore_id: Option<u64>) -> laravel::Result<()> {
    let existing = Role::query().filter(Role::name.eq(name)).first().await?;
    if existing.is_some_and(|role| Some(role.id) != ignore_id) {
        invalid!(name => "This role name is already in use.");
    }
    Ok(())
}

pub async fn store(user: Authenticated<User>, Valid(form): Valid<SaveRole>) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::ROLES_MANAGE).await?;

    let name = normalized_name(&form.name);
    if !valid_name(&name) {
        invalid!(name => "The name may contain lowercase letters, numbers, underscores and dashes.");
    }
    validate_name_unique(&name, None).await?;

    let permission_ids = validate_permissions(&form.permissions).await?;

    let role = create!(Role {
        name: &name,
        label: form.label.trim(),
        description: form.description.as_deref().map(str::trim).filter(|v| !v.is_empty()).map(str::to_owned),
        is_system: false,
        ..
    })
    .await?;

    role.permissions().sync(&permission_ids).await?;

    audit::record(
        Some(&user),
        "roles.created",
        &format!("Created role '{}' ({})", role.label, role.name),
    )
    .await?;

    Ok(Redirect::to("/admin/roles").with("status", format!("Role {} was created.", role.label)))
}

pub async fn update(
    user: Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<SaveRole>,
) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::ROLES_MANAGE).await?;

    let Some(mut role) = Role::query()
        .with(Role::permissions)
        .filter(Role::id.eq(id))
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    let requested_name = normalized_name(&form.name);

    if role.is_system {
        if requested_name != role.name {
            invalid!(name => "The name of a system role cannot be changed.");
        }
    } else {
        if !valid_name(&requested_name) {
            invalid!(name => "The name may contain lowercase letters, numbers, underscores and dashes.");
        }
        validate_name_unique(&requested_name, Some(role.id)).await?;
    }

    let permission_ids = validate_permissions(&form.permissions).await?;

    let new_name = if role.is_system {
        role.name.clone()
    } else {
        requested_name
    };

    update!(role {
        name: &new_name,
        label: form.label.trim(),
        description: form.description.as_deref().map(str::trim).filter(|v| !v.is_empty()).map(str::to_owned),
    })
    .await?;

    role.permissions().sync(&permission_ids).await?;

    audit::record(
        Some(&user),
        "roles.updated",
        &format!("Updated role '{}' ({})", role.label, role.name),
    )
    .await?;

    Ok(Redirect::to("/admin/roles").with("status", format!("Role {} was updated.", role.label)))
}

pub async fn destroy(user: Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::ROLES_MANAGE).await?;

    let Some(role) = Role::query().filter(Role::id.eq(id)).first().await? else {
        return Err(laravel::abort(404));
    };

    if role.is_system {
        return Err(laravel::abort(403));
    }

    let label = role.label.clone();
    let name = role.name.clone();
    role.delete().await?;

    audit::record(Some(&user), "roles.deleted", &format!("Deleted role '{}' ({})", label, name)).await?;

    Ok(Redirect::to("/admin/roles").with("status", format!("Role {label} was deleted.")))
}
