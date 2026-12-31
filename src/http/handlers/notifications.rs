use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{Notification, User};
use crate::support::{audit, mail, notifications as notification_support};

#[laravel::input]
#[validate(authenticated)]
pub struct SavePreferences {
    billing: Option<String>,
    monitoring: Option<String>,
    system: Option<String>,
}

#[derive(Serialize)]
pub struct NotificationRow {
    pub id: u64,
    pub notification_type: String,
    pub title: String,
    pub body: String,
    pub level: String,
    pub action_url: Option<String>,
    pub read_at: Option<String>,
    pub created_at: String,
}

#[derive(Serialize)]
pub struct PreferenceRow {
    pub key: String,
    pub label: String,
    pub email_enabled: bool,
}

fn truthy(value: Option<&str>) -> bool {
    matches!(value.map(str::trim), Some("1" | "true" | "on"))
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    let notifications = Notification::query()
        .filter(Notification::user_id.eq(user.id))
        .order_by(Notification::id.desc())
        .limit(100)
        .get()
        .await?;

    let rows: Vec<NotificationRow> = notifications
        .iter()
        .map(|notification| NotificationRow {
            id: notification.id,
            notification_type: notification.notification_type.clone(),
            title: notification.title.clone(),
            body: notification.body.clone(),
            level: notification.level.clone(),
            action_url: notification.action_url.clone(),
            read_at: notification.read_at.map(|value| value.to_string()),
            created_at: notification.created_at.to_string(),
        })
        .collect();
    let unread = notifications
        .iter()
        .filter(|notification| notification.read_at.is_none())
        .count();

    let mut preferences = Vec::new();
    for (key, label) in notification_support::TYPES {
        preferences.push(PreferenceRow {
            key: (*key).to_owned(),
            label: (*label).to_owned(),
            email_enabled: notification_support::email_preference_enabled(user.id, key).await?,
        });
    }

    Ok(inertia::render(
        "Notifications/Index",
        props! {
            notifications => rows,
            unreadCount => unread,
            emailPreferences => preferences,
            emailConfigured => mail::is_configured().await?,
        },
    ))
}

pub async fn update_preferences(
    user: Authenticated<User>,
    Valid(form): Valid<SavePreferences>,
) -> laravel::Result<Redirect> {
    let billing = truthy(form.billing.as_deref());
    let monitoring = truthy(form.monitoring.as_deref());
    let system = truthy(form.system.as_deref());

    notification_support::set_email_preference(user.id, notification_support::TYPE_BILLING, billing).await?;
    notification_support::set_email_preference(user.id, notification_support::TYPE_MONITORING, monitoring).await?;
    notification_support::set_email_preference(user.id, notification_support::TYPE_SYSTEM, system).await?;

    audit::record(
        Some(&user),
        "notifications.preferences_updated",
        &format!(
            "Updated email notification preferences: billing {}, monitoring {}, system {}",
            if billing { "on" } else { "off" },
            if monitoring { "on" } else { "off" },
            if system { "on" } else { "off" }
        ),
    )
    .await?;

    Ok(Redirect::to("/notifications").with("status", "Email notification preferences were saved."))
}

pub async fn mark_read(
    user: Authenticated<User>,
    Params(notification_id): Params<u64>,
) -> laravel::Result<Redirect> {
    if !notification_support::mark_read(user.id, notification_id).await? {
        return Err(laravel::abort(404));
    }
    Ok(Redirect::to("/notifications"))
}

pub async fn mark_all_read(user: Authenticated<User>) -> laravel::Result<Redirect> {
    notification_support::mark_all_read(user.id).await?;
    Ok(Redirect::to("/notifications").with("status", "All notifications were marked as read."))
}
