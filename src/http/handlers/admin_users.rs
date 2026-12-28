use laravel::db::{self, col};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::json;

use crate::models::User;
use crate::support::{access, permissions};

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
    joined_at: Timestamp,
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
            joined_at: user.created_at,
        })
        .collect();

    Ok(inertia::render(
        "Admin/Users",
        props! {
            users => rows,
            filters => json!({ "q": search }),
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
