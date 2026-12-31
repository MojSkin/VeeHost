use app::models::{Invoice, Node, Notification, Role, Tenant, User};
use app::support::permissions as catalog;
use app::support::{billing, monitoring, notifications};
use laravel::model::create;
use laravel::testing::prelude::*;
use veehost_protocol::HeartbeatMetrics;

fn unique() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64
}

async fn user_with_role(role_name: &str) -> laravel::Result<User> {
    let user = User::factory().create().await?;
    let role = Role::query()
        .filter(Role::name.eq(role_name))
        .first_or_fail()
        .await?;
    user.roles().attach(role.id).await?;
    Ok(user)
}

#[laravel::test]
async fn paid_invoice_notifies_tenant_and_owner_can_read_it(app: Application) -> laravel::Result<()> {
    let admin = user_with_role(catalog::ADMIN_ROLE).await?;
    let owner = user_with_role(catalog::CUSTOMER_ROLE).await?;
    let other = user_with_role(catalog::CUSTOMER_ROLE).await?;
    let value = unique();

    let tenant = create!(Tenant {
        parent_id: None,
        name: format!("Notify Tenant {value}"),
        slug: format!("notify-tenant-{value}"),
        owner_id: Some(owner.id),
        status: "active",
    })
    .await?;

    let mut invoice = create!(Invoice {
        tenant_id: tenant.id,
        subscription_id: None,
        number: format!("INV-NOTIFY-{value}"),
        amount_cents: 2500,
        currency: "USD",
        status: "unpaid",
        issued_at: laravel::now(),
        due_at: None,
        paid_at: None,
    })
    .await?;

    billing::mark_invoice_paid(&mut invoice, "manual", None).await?;

    let rows = Notification::query()
        .filter(Notification::user_id.eq(owner.id))
        .get()
        .await?;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].title, "Invoice paid");
    assert_eq!(rows[0].level, "success");
    assert_eq!(rows[0].action_url.as_deref(), Some("/billing"));
    assert!(rows[0].read_at.is_none());

    let page = app
        .get("/notifications")
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(page.prop("unreadCount").and_then(|value| value.as_u64()), Some(1));
    page.component("Notifications/Index")
        .has_count("notifications", 1);

    // Another user cannot mark this notification as read.
    app.post(format!("/notifications/{}/read", rows[0].id))
        .acting_as(&other)
        .await
        .assert_not_found();

    app.post(format!("/notifications/{}/read", rows[0].id))
        .acting_as(&owner)
        .await
        .assert_redirect_to("/notifications");

    let unread = notifications::unread_count(owner.id).await?;
    assert_eq!(unread, 0);

    app.get("/notifications")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .has_count("notifications", 1);
    assert_eq!(
        Notification::query()
            .filter(Notification::user_id.eq(owner.id))
            .first_or_fail()
            .await?
            .read_at
            .is_some(),
        true
    );

    let _ = admin;
    Ok(())
}

#[laravel::test]
async fn admin_marks_all_notifications_read_and_node_alerts_notify_admins(
    app: Application,
) -> laravel::Result<()> {
    let admin = user_with_role(catalog::ADMIN_ROLE).await?;
    let value = unique();

    let node = create!(Node {
        name: format!("notify-node-{value}"),
        hostname: Some("notify.example.com".to_owned()),
        ip_address: Some("203.0.113.99".to_owned()),
        status: "online",
        last_seen_at: Some(laravel::now()),
    })
    .await?;

    monitoring::record_node_metrics(
        node.id,
        &HeartbeatMetrics {
            cpu_percent: Some(97),
            memory_percent: Some(50),
            disk_percent: Some(91),
            load_1: None,
            load_5: None,
            load_15: None,
        },
    )
    .await?;

    let rows = Notification::query()
        .filter(Notification::user_id.eq(admin.id))
        .get()
        .await?;
    assert!(rows.len() >= 2, "expected alerts for cpu and disk, got {}", rows.len());
    assert!(rows.iter().any(|row| row.title.contains("cpu_percent") && row.level == "critical"));
    assert!(rows.iter().any(|row| row.title.contains("disk_percent") && row.level == "warning"));

    // Repeating the same alert does not notify again.
    let before = rows.len();
    monitoring::record_node_metrics(
        node.id,
        &HeartbeatMetrics {
            cpu_percent: Some(98),
            memory_percent: Some(50),
            disk_percent: Some(92),
            load_1: None,
            load_5: None,
            load_15: None,
        },
    )
    .await?;
    let after = Notification::query()
        .filter(Notification::user_id.eq(admin.id))
        .count()
        .await? as usize;
    assert_eq!(after, before);

    app.post("/notifications/read-all")
        .acting_as(&admin)
        .await
        .assert_redirect_to("/notifications");
    assert_eq!(notifications::unread_count(admin.id).await?, 0);

    app.get("/notifications")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Notifications/Index");

    Ok(())
}
