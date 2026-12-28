use crate::models::{Role, User};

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
