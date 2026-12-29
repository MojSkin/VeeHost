use crate::models::{Role, Tenant, User};

pub async fn permissions_for(user: &User) -> laravel::Result<Vec<String>> {
    let roles = user.roles().query().with(Role::permissions).get().await?;

    let mut names = Vec::new();
    for role in &roles {
        for permission in &role.permissions {
            names.push(permission.name.clone());
        }
    }

    names.sort();
    names.dedup();

    Ok(names)
}

pub async fn has_permission(user: &User, permission: &str) -> laravel::Result<bool> {
    Ok(permissions_for(user).await?.iter().any(|name| name == permission))
}

pub async fn authorize(user: &User, permission: &str) -> laravel::Result<()> {
    if has_permission(user, permission).await? {
        Ok(())
    } else {
        Err(laravel::abort(403))
    }
}

/// True when the user administers the platform or belongs to the tenant.
pub async fn can_access_tenant(user: &User, tenant_id: u64) -> laravel::Result<bool> {
    if has_permission(user, crate::support::permissions::ADMIN_ACCESS).await? {
        return Ok(true);
    }

    let Some(tenant) = Tenant::query()
        .with(Tenant::users)
        .filter(Tenant::id.eq(tenant_id))
        .first()
        .await?
    else {
        return Ok(false);
    };

    if tenant.owner_id == Some(user.id) {
        return Ok(true);
    }

    Ok(tenant.users.iter().any(|member| member.id == user.id))
}
