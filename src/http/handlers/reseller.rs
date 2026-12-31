use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{Tenant, User, Website};
use crate::support::{access, audit, hosting, permissions, web_server};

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

#[laravel::input]
#[validate(authenticated)]
pub struct SaveTenant {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(max_length(100))]
    slug: Option<String>,
    #[validate(max_length(255))]
    owner_email: Option<String>,
}

#[derive(Serialize)]
pub struct TenantRow {
    pub id: u64,
    pub name: String,
    pub slug: String,
    pub status: String,
    pub owner_email: Option<String>,
    pub websites: usize,
    pub users: Vec<TenantUserRow>,
}

/// The tenant the reseller belongs to as owner or member, preferring a root tenant.
async fn root_tenant(user: &User) -> laravel::Result<Option<Tenant>> {
    let tenants = Tenant::query()
        .with(Tenant::users)
        .order_by(Tenant::id.asc())
        .get()
        .await?;

    let belongs = |tenant: &Tenant| {
        tenant.owner_id == Some(user.id) || tenant.users.iter().any(|member| member.id == user.id)
    };
    let root = tenants.iter().find(|tenant| tenant.parent_id.is_none() && belongs(tenant));
    if let Some(tenant) = root {
        return Ok(Some(tenant.clone()));
    }

    Ok(tenants.into_iter().find(belongs))
}

async fn require_root(user: &User) -> laravel::Result<Tenant> {
    match root_tenant(user).await? {
        Some(tenant) => Ok(tenant),
        None => hosting::personal_tenant(user).await,
    }
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    access::authorize(&user, permissions::RESELLER_VIEW).await?;
    let root = require_root(&user).await?;

    let tenants = Tenant::query()
        .with(Tenant::users)
        .order_by(Tenant::id.asc())
        .get()
        .await?;
    let children: Vec<Tenant> = tenants
        .into_iter()
        .filter(|tenant| tenant.parent_id == Some(root.id))
        .collect();

    let users = User::query().get().await?;
    let mut rows = Vec::with_capacity(children.len());
    for tenant in children {
        let websites = Website::query().filter(Website::tenant_id.eq(tenant.id)).get().await?.len();
        let owner_email = tenant.owner_id.and_then(|owner_id| {
            users
                .iter()
                .find(|user| user.id == owner_id)
                .map(|user| user.email.clone())
        });
        rows.push(TenantRow {
            id: tenant.id,
            name: tenant.name,
            slug: tenant.slug,
            status: tenant.status,
            owner_email,
            websites,
            users: tenant
                .users
                .into_iter()
                .map(|member| TenantUserRow {
                    id: member.id,
                    name: member.name.clone(),
                    email: member.email.clone(),
                })
                .collect(),
        });
    }

    Ok(inertia::render(
        "Reseller/Index",
        props! {
            tenants => rows,
            canManage => access::has_permission(&user, permissions::RESELLER_MANAGE).await?,
        },
    ))
}

pub async fn store_tenant(user: Authenticated<User>, Valid(form): Valid<SaveTenant>) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::RESELLER_MANAGE).await?;
    let root = require_root(&user).await?;

    let name = form.name.trim().to_owned();
    if name.is_empty() {
        invalid!(name => "The tenant name is required.");
    }
    let slug = form
        .slug
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| web_server::slugify(&name));
    if !web_server::valid_slug(&slug) {
        invalid!(slug => "The slug may contain lowercase letters, numbers and dashes.");
    }
    if Tenant::query().filter(Tenant::slug.eq(&slug)).first().await?.is_some() {
        invalid!(slug => "This slug is already in use.");
    }

    let owner = match form
        .owner_email
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(email) => {
            let email = email.to_lowercase();
            let Some(owner) = User::query().filter(User::email.eq(&email)).first().await? else {
                invalid!(owner_email => "No user matches this email.");
            };
            Some(owner)
        }
        None => None,
    };

    let tenant = create!(Tenant {
        name: name.as_str(),
        slug: slug.as_str(),
        owner_id: owner.as_ref().map(|owner| owner.id),
        parent_id: Some(root.id),
        status: "active",
    })
    .await?;

    if let Some(owner) = &owner {
        tenant.users().attach_missing([owner.id]).await?;
    }

    audit::record(
        Some(&user),
        "reseller.tenant_created",
        &format!("Created reseller tenant '{}' ({})", tenant.name, tenant.slug),
    )
    .await?;

    Ok(Redirect::to("/reseller").with("status", format!("Tenant {} was created.", tenant.name)))
}

async fn change_status(user: &User, tenant_id: u64, status: &str) -> laravel::Result<Redirect> {
    access::authorize(user, permissions::RESELLER_MANAGE).await?;
    let root = require_root(user).await?;

    let Some(mut tenant) = Tenant::query().filter(Tenant::id.eq(tenant_id)).first().await? else {
        return Err(laravel::abort(404));
    };
    if tenant.parent_id != Some(root.id) {
        return Err(laravel::abort(403));
    }

    let name = tenant.name.clone();
    update!(tenant { status }).await?;
    hosting::sync_tenant_suspension(tenant.id, status == "suspended").await?;

    audit::record(
        Some(user),
        "reseller.tenant_status_changed",
        &format!("Set reseller tenant '{}' to {}", name, status),
    )
    .await?;

    Ok(Redirect::to("/reseller").with("status", format!("Tenant {name} is now {status}.")))
}

async fn managed_child_tenant(user: &User, tenant_id: u64) -> laravel::Result<Tenant> {
    let root = require_root(user).await?;
    let Some(tenant) = Tenant::query().filter(Tenant::id.eq(tenant_id)).first().await? else {
        return Err(laravel::abort(404));
    };
    if tenant.parent_id != Some(root.id) {
        return Err(laravel::abort(403));
    }
    Ok(tenant)
}

pub async fn add_member(
    user: Authenticated<User>,
    Params(tenant_id): Params<u64>,
    Valid(form): Valid<AddMemberForm>,
) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::RESELLER_MANAGE).await?;
    let tenant = managed_child_tenant(&user, tenant_id).await?;

    let identifier = form.identifier.trim().to_owned();
    let Some(member) = User::query()
        .filter(User::email.eq(&identifier) | User::name.eq(&identifier))
        .first()
        .await?
    else {
        invalid!(identifier => "No user matches this email or name.");
    };

    let members = tenant.users().get().await?;
    if members.iter().any(|existing| existing.id == member.id) {
        invalid!(identifier => "This user is already a member of the tenant.");
    }

    tenant.users().attach(member.id).await?;

    audit::record(
        Some(&user),
        "reseller.tenant_member_added",
        &format!("Added {} to reseller tenant '{}'", member.email, tenant.name),
    )
    .await?;

    Ok(Redirect::to("/reseller").with("status", format!("{} was added to {}.", member.email, tenant.name)))
}

pub async fn remove_member(
    user: Authenticated<User>,
    Params((tenant_id, user_id)): Params<(u64, u64)>,
) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::RESELLER_MANAGE).await?;
    let tenant = managed_child_tenant(&user, tenant_id).await?;

    let members = tenant.users().get().await?;
    let Some(member) = members.iter().find(|existing| existing.id == user_id) else {
        return Err(laravel::abort(404));
    };
    let email = member.email.clone();

    tenant.users().detach(user_id).await?;

    audit::record(
        Some(&user),
        "reseller.tenant_member_removed",
        &format!("Removed {} from reseller tenant '{}'", email, tenant.name),
    )
    .await?;

    Ok(Redirect::to("/reseller").with("status", format!("{} was removed from {}.", email, tenant.name)))
}

pub async fn suspend_tenant(user: Authenticated<User>, Params(tenant_id): Params<u64>) -> laravel::Result<Redirect> {
    change_status(&user, tenant_id, "suspended").await
}

pub async fn activate_tenant(user: Authenticated<User>, Params(tenant_id): Params<u64>) -> laravel::Result<Redirect> {
    change_status(&user, tenant_id, "active").await
}
