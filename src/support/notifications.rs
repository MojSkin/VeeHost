use laravel::model::{create, update};
use laravel::time::Timestamp;

use crate::models::{Notification, Role, Tenant, User};
use crate::support::permissions;

pub async fn send(
    user_id: u64,
    title: &str,
    body: &str,
    level: &str,
    action_url: Option<&str>,
) -> laravel::Result<Notification> {
    let level = match level {
        "warning" | "critical" | "success" => level,
        _ => "info",
    };

    let notification = create!(Notification {
        user_id,
        title,
        body,
        level,
        action_url,
        read_at: None::<Timestamp>,
    })
    .await?;

    let _ = crate::support::mail::send_notification_copy(user_id, title, body).await;
    Ok(notification)
}

/// Notify the owner and members of a tenant once per user.
pub async fn notify_tenant(
    tenant_id: u64,
    title: &str,
    body: &str,
    level: &str,
    action_url: Option<&str>,
) -> laravel::Result<usize> {
    let Some(tenant) = Tenant::query()
        .with(Tenant::users)
        .filter(Tenant::id.eq(tenant_id))
        .first()
        .await?
    else {
        return Ok(0);
    };

    let mut user_ids: Vec<u64> = tenant.users.iter().map(|user| user.id).collect();
    if let Some(owner_id) = tenant.owner_id {
        user_ids.push(owner_id);
    }
    user_ids.sort();
    user_ids.dedup();

    let mut sent = 0;
    for user_id in user_ids {
        if User::query().filter(User::id.eq(user_id)).first().await?.is_some() {
            send(user_id, title, body, level, action_url).await?;
            sent += 1;
        }
    }
    Ok(sent)
}

/// Notify every platform administrator.
pub async fn notify_admins(
    title: &str,
    body: &str,
    level: &str,
    action_url: Option<&str>,
) -> laravel::Result<usize> {
    let admin_roles = Role::query()
        .filter(Role::name.eq(permissions::ADMIN_ROLE) | Role::name.eq(permissions::SUPER_ADMIN_ROLE))
        .get()
        .await?;
    let admin_role_ids: Vec<u64> = admin_roles.iter().map(|role| role.id).collect();
    if admin_role_ids.is_empty() {
        return Ok(0);
    }

    let users = User::query().with(User::roles).get().await?;
    let mut sent = 0;
    for user in users {
        if user
            .roles
            .iter()
            .any(|role| admin_role_ids.contains(&role.id))
        {
            send(user.id, title, body, level, action_url).await?;
            sent += 1;
        }
    }
    Ok(sent)
}

pub async fn unread_count(user_id: u64) -> laravel::Result<usize> {
    let notifications = Notification::query()
        .filter(Notification::user_id.eq(user_id))
        .get()
        .await?;
    Ok(notifications
        .iter()
        .filter(|notification| notification.read_at.is_none())
        .count())
}

pub async fn mark_read(user_id: u64, notification_id: u64) -> laravel::Result<bool> {
    let Some(mut notification) = Notification::query()
        .filter(Notification::id.eq(notification_id) & Notification::user_id.eq(user_id))
        .first()
        .await?
    else {
        return Ok(false);
    };
    if notification.read_at.is_none() {
        update!(notification { read_at: Some(laravel::now()) }).await?;
    }
    Ok(true)
}

pub async fn mark_all_read(user_id: u64) -> laravel::Result<usize> {
    let notifications = Notification::query()
        .filter(Notification::user_id.eq(user_id))
        .get()
        .await?;
    let mut updated = 0;
    for mut notification in notifications {
        if notification.read_at.is_none() {
            update!(notification { read_at: Some(laravel::now()) }).await?;
            updated += 1;
        }
    }
    Ok(updated)
}
