use laravel::db::{self, col};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::json;

use crate::models::{Role, User};
use crate::support::{access, audit, permissions, settings};

#[laravel::query]
#[derive(Serialize)]
pub struct UserFilters {
    #[default]
    #[validate(max_length(100))]
    q: String,
    #[default = 1]
    #[validate(min_value(1))]
    page: u32,
}

#[derive(Serialize)]
pub struct UserRow {
    id: u64,
    name: String,
    email: String,
    roles: Vec<String>,
    role_names: Vec<String>,
    joined_at: Timestamp,
}

#[derive(Serialize)]
pub struct RoleOptionRow {
    name: String,
    label: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct SaveUser {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    email: String,
    #[validate(max_length(255))]
    password: Option<String>,
    #[serde(default)]
    roles: Vec<String>,
}

pub async fn index(user: Authenticated<User>, Query(filters): Query<UserFilters>) -> laravel::Result<Page> {
    access::authorize(&user, permissions::USERS_VIEW).await?;

    let search = filters.q.trim().to_owned();
    let term = (!search.is_empty()).then(|| search.clone());

    let users = User::query()
        .filter(db::any_present([
            col("name").contains_if_some(term.clone()),
            col("email").contains_if_some(term),
        ]))
        .with(User::roles)
        .order_by(User::id.desc())
        .paginate(15)
        .await?;

    let total = users.total();
    let current_page = users.current_page();
    let last_page = users.last_page().max(1);
    let per_page = users.per_page();
    let from = (total > 0).then(|| (current_page.saturating_sub(1)) * per_page + 1);
    let to = (total > 0).then(|| (current_page * per_page).min(total));

    let rows: Vec<UserRow> = users
        .items()
        .iter()
        .map(|user| UserRow {
            id: user.id,
            name: user.name.clone(),
            email: user.email.clone(),
            roles: user.roles.iter().map(|role| role.label.clone()).collect(),
            role_names: user.roles.iter().map(|role| role.name.clone()).collect(),
            joined_at: user.created_at,
        })
        .collect();

    let role_rows: Vec<RoleOptionRow> = Role::query()
        .order_by(Role::id.asc())
        .get()
        .await?
        .into_iter()
        .map(|role| RoleOptionRow {
            name: role.name,
            label: role.label,
        })
        .collect();

    Ok(inertia::render(
        "Admin/Users",
        props! {
            users => rows,
            roles => role_rows,
            filters => json!({ "q": search }),
            canManage => access::has_permission(&user, permissions::USERS_MANAGE).await?,
            currentUserId => user.id,
            pagination => json!({
                "currentPage": current_page,
                "lastPage": last_page,
                "perPage": per_page,
                "total": total,
                "from": from,
                "to": to,
            }),
        },
    ))
}

async fn resolve_roles(names: &[String]) -> laravel::Result<Vec<u64>> {
    let roles = Role::query().get().await?;
    let mut ids = Vec::new();
    for name in names {
        let name = name.trim();
        let Some(role) = roles.iter().find(|role| role.name == name) else {
            invalid!(roles => "One or more selected roles do not exist.");
        };
        ids.push(role.id);
    }
    ids.sort();
    ids.dedup();
    Ok(ids)
}

async fn ensure_unique_email(email: &str, ignore_id: Option<u64>) -> laravel::Result<()> {
    let existing = User::query().filter(User::email.eq(email)).first().await?;
    if existing.is_some_and(|user| Some(user.id) != ignore_id) {
        invalid!(email => "This email address is already in use.");
    }
    Ok(())
}

async fn super_admin_role_id() -> laravel::Result<Option<u64>> {
    Ok(Role::query()
        .filter(Role::name.eq(permissions::SUPER_ADMIN_ROLE))
        .first()
        .await?
        .map(|role| role.id))
}

async fn has_other_super_admin(except_user_id: u64) -> laravel::Result<bool> {
    let Some(role_id) = super_admin_role_id().await? else {
        return Ok(false);
    };
    let users = User::query().with(User::roles).get().await?;
    Ok(users.iter().any(|user| {
        user.id != except_user_id && user.roles.iter().any(|role| role.id == role_id)
    }))
}

pub async fn store(user: Authenticated<User>, Valid(form): Valid<SaveUser>) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::USERS_MANAGE).await?;

    let name = form.name.trim().to_owned();
    if name.is_empty() {
        invalid!(name => "The name is required.");
    }
    let email = form.email.trim().to_ascii_lowercase();
    ensure_unique_email(&email, None).await?;

    let password = form
        .password
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    let Some(password) = password else {
        invalid!(password => "The password is required.");
    };
    settings::enforce_password(&password).await?;

    let role_ids = resolve_roles(&form.roles).await?;

    let created = create!(User {
        name: name.as_str(),
        email: email.as_str(),
        password: password.as_str(),
        email_verified_at: Some(laravel::now()),
    })
    .await?;

    if !role_ids.is_empty() {
        created.roles().sync(&role_ids).await?;
    }

    audit::record(
        Some(&user),
        "users.created",
        &format!("Created user '{}' ({})", created.name, created.email),
    )
    .await?;

    Ok(Redirect::to("/admin/users").with("status", format!("User {} was created.", created.email)))
}

pub async fn update(
    user: Authenticated<User>,
    Params(user_id): Params<u64>,
    Valid(form): Valid<SaveUser>,
) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::USERS_MANAGE).await?;

    let Some(mut target) = User::query()
        .with(User::roles)
        .filter(User::id.eq(user_id))
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    let name = form.name.trim().to_owned();
    if name.is_empty() {
        invalid!(name => "The name is required.");
    }
    let email = form.email.trim().to_ascii_lowercase();
    ensure_unique_email(&email, Some(target.id)).await?;

    let role_ids = resolve_roles(&form.roles).await?;
    if let Some(super_admin_id) = super_admin_role_id().await?
        && target.roles.iter().any(|role| role.id == super_admin_id)
        && !role_ids.contains(&super_admin_id)
        && !has_other_super_admin(target.id).await?
    {
        invalid!(roles => "The last super administrator must keep the super administrator role.");
    }

    update!(target {
        name: name.as_str(),
        email: email.as_str(),
    })
    .await?;

    let password = form
        .password
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    let password_changed = password.is_some();
    if let Some(password) = password {
        settings::enforce_password(&password).await?;
        update!(target { password: password.as_str() }).await?;
    }

    target.roles().sync(&role_ids).await?;

    audit::record(
        Some(&user),
        "users.updated",
        &format!(
            "Updated user '{}' ({}){}",
            target.name,
            target.email,
            if password_changed { " and changed the password" } else { "" }
        ),
    )
    .await?;

    Ok(Redirect::to("/admin/users").with("status", format!("User {} was updated.", target.email)))
}

pub async fn destroy(
    user: Authenticated<User>,
    Params(user_id): Params<u64>,
) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::USERS_MANAGE).await?;

    let Some(target) = User::query()
        .with(User::roles)
        .filter(User::id.eq(user_id))
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    if target.id == user.id {
        invalid!(user => "You cannot delete your own account.");
    }
    if let Some(super_admin_id) = super_admin_role_id().await?
        && target.roles.iter().any(|role| role.id == super_admin_id)
        && !has_other_super_admin(target.id).await?
    {
        invalid!(user => "The last super administrator cannot be deleted.");
    }

    let email = target.email.clone();
    target.delete().await?;

    audit::record(
        Some(&user),
        "users.deleted",
        &format!("Deleted user '{email}'"),
    )
    .await?;

    Ok(Redirect::to("/admin/users").with("status", format!("User {email} was deleted.")))
}
