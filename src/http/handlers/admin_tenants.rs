use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::{invalid, InvalidInput};
use serde::Serialize;

use crate::models::{Tenant, User};
use crate::support::{access, permissions};

#[laravel::input]
#[validate(authenticated)]
pub struct AddMemberForm {
    #[validate(required, max_length(255))]
    pub identifier: String,
}

#[derive(Serialize)]
pub struct TenantUserRow {
    pub id: u64,
    pub name: String,
    pub email: String,
}

#[derive(Serialize)]
pub struct TenantRow {
    pub id: u64,
    pub name: String,
    pub slug: String,
    pub status: String,
    pub users: Vec<TenantUserRow>,
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    access::authorize(&user, permissions::TENANTS_VIEW).await?;

    let tenants = Tenant::query()
        .with(Tenant::users)
        .order_by(Tenant::name.asc())
        .get()
        .await?;

    let rows: Vec<TenantRow> = tenants
        .into_iter()
        .map(|tenant| TenantRow {
            id: tenant.id,
            name: tenant.name.clone(),
            slug: tenant.slug.clone(),
            status: tenant.status.clone(),
            users: tenant
                .users
                .into_iter()
                .map(|user| TenantUserRow {
                    id: user.id,
                    name: user.name.clone(),
                    email: user.email.clone(),
                })
                .collect(),
        })
        .collect();

    Ok(inertia::render("Admin/Tenants", props! { tenants => rows }))
}

pub async fn add_member(
    user: Authenticated<User>,
    Params(tenant_id): Params<u64>,
    Valid(form): Valid<AddMemberForm>,
) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::TENANTS_MANAGE).await?;

    let Some(tenant) = Tenant::query().filter(Tenant::id.eq(tenant_id)).first().await? else {
        return Err(laravel::abort(404));
    };

    let identifier = form.identifier.trim().to_owned();
    let Some(member) = User::query()
        .filter(User::email.eq(&identifier) | User::name.eq(&identifier))
        .first()
        .await?
    else {
        let mut errors = InvalidInput::new();
        errors.add("identifier", "No user matches this email or name.");
        return Err(errors.into());
    };

    let members = tenant.users().get().await?;
    if members.iter().any(|existing| existing.id == member.id) {
        invalid!(identifier => "This user is already a member of the tenant.");
    }

    tenant.users().attach(member.id).await?;

    Ok(Redirect::to("/admin/tenants"))
}

pub async fn remove_member(
    user: Authenticated<User>,
    Params((tenant_id, user_id)): Params<(u64, u64)>,
) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::TENANTS_MANAGE).await?;

    let Some(tenant) = Tenant::query().filter(Tenant::id.eq(tenant_id)).first().await? else {
        return Err(laravel::abort(404));
    };

    let members = tenant.users().get().await?;
    if !members.iter().any(|existing| existing.id == user_id) {
        return Err(laravel::abort(404));
    }

    tenant.users().detach(user_id).await?;

    Ok(Redirect::to("/admin/tenants"))
}
