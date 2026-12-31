use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{Notification, User};
use crate::support::notifications as notification_support;

#[derive(Serialize)]
pub struct NotificationRow {
    pub id: u64,
    pub title: String,
    pub body: String,
    pub level: String,
    pub action_url: Option<String>,
    pub read_at: Option<String>,
    pub created_at: String,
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

    Ok(inertia::render(
        "Notifications/Index",
        props! {
            notifications => rows,
            unreadCount => unread,
        },
    ))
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
