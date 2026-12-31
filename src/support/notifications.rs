use laravel::model::{create, update};
use laravel::time::Timestamp;

use crate::models::{Notification, NotificationPreference, Role, Tenant, User};
use crate::support::permissions;

pub const TYPE_BILLING: &str = "billing";
pub const TYPE_MONITORING: &str = "monitoring";
pub const TYPE_SYSTEM: &str = "system";

/// Notification types users can choose email delivery for.
pub const TYPES: &[(&str, &str)] = &[
    (TYPE_BILLING, "Billing"),
    (TYPE_MONITORING, "Monitoring"),
    (TYPE_SYSTEM, "System"),
];

pub fn valid_type(notification_type: &str) -> bool {
    TYPES.iter().any(|(key, _)| *key == notification_type)
}

fn normalized_type(notification_type: &str) -> &str {
    if valid_type(notification_type) {
        notification_type
    } else {
        TYPE_SYSTEM
    }
}

pub async fn email_preference_enabled(user_id: u64, notification_type: &str) -> laravel::Result<bool> {
    let notification_type = normalized_type(notification_type);
    let Some(preference) = NotificationPreference::query()
        .filter(
            NotificationPreference::user_id.eq(user_id)
                & NotificationPreference::notification_type.eq(notification_type),
        )
        .first()
        .await?
    else {
        // Default: email delivery is enabled for every type until the user changes it.
        return Ok(true);
    };
    Ok(preference.email_enabled)
}

pub async fn set_email_preference(
    user_id: u64,
    notification_type: &str,
    enabled: bool,
) -> laravel::Result<()> {
    if !valid_type(notification_type) {
        return Ok(());
    }
    match NotificationPreference::query()
        .filter(
            NotificationPreference::user_id.eq(user_id)
                & NotificationPreference::notification_type.eq(notification_type),
        )
        .first()
        .await?
    {
        Some(mut preference) => {
            update!(preference { email_enabled: enabled }).await?;
        }
        None => {
            create!(NotificationPreference {
                user_id,
                notification_type,
                email_enabled: enabled,
            })
            .await?;
        }
    }
    Ok(())
}

pub async fn send_typed(
    user_id: u64,
    notification_type: &str,
    title: &str,
    body: &str,
    level: &str,
    action_url: Option<&str>,
) -> laravel::Result<Notification> {
    let level = match level {
        "warning" | "critical" | "success" => level,
        _ => "info",
    };
    let notification_type = normalized_type(notification_type);

    let notification = create!(Notification {
        user_id,
        notification_type,
        title,
        body,
        level,
        action_url,
        read_at: None::<Timestamp>,
    })
    .await?;

    if email_preference_enabled(user_id, notification_type).await? {
        let _ = crate::support::mail::send_notification_copy(
            user_id,
            notification_type,
            title,
            body,
            level,
        )
        .await;
    }
    Ok(notification)
}

pub async fn send(
    user_id: u64,
    title: &str,
    body: &str,
    level: &str,
    action_url: Option<&str>,
) -> laravel::Result<Notification> {
    send_typed(user_id, TYPE_SYSTEM, title, body, level, action_url).await
}

async fn tenant_user_ids(tenant_id: u64) -> laravel::Result<Vec<u64>> {
    let Some(tenant) = Tenant::query()
        .with(Tenant::users)
        .filter(Tenant::id.eq(tenant_id))
        .first()
        .await?
    else {
        return Ok(Vec::new());
    };

    let mut user_ids: Vec<u64> = tenant.users.iter().map(|user| user.id).collect();
    if let Some(owner_id) = tenant.owner_id {
        user_ids.push(owner_id);
    }
    user_ids.sort();
    user_ids.dedup();
    Ok(user_ids)
}

pub async fn notify_tenant_typed(
    tenant_id: u64,
    notification_type: &str,
    title: &str,
    body: &str,
    level: &str,
    action_url: Option<&str>,
) -> laravel::Result<usize> {
    let mut sent = 0;
    for user_id in tenant_user_ids(tenant_id).await? {
        if User::query().filter(User::id.eq(user_id)).first().await?.is_some() {
            send_typed(user_id, notification_type, title, body, level, action_url).await?;
            sent += 1;
        }
    }
    Ok(sent)
}

/// Notify the owner and members of a tenant once per user.
pub async fn notify_tenant(
    tenant_id: u64,
    title: &str,
    body: &str,
    level: &str,
    action_url: Option<&str>,
) -> laravel::Result<usize> {
    notify_tenant_typed(tenant_id, TYPE_SYSTEM, title, body, level, action_url).await
}

pub async fn notify_admins_typed(
    notification_type: &str,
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
            send_typed(user.id, notification_type, title, body, level, action_url).await?;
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
    notify_admins_typed(TYPE_SYSTEM, title, body, level, action_url).await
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
