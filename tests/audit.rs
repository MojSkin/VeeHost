use app::models::{AuditLog, Role, User};
use app::support::permissions as catalog;
use laravel::testing::prelude::*;

async fn grant_role(user: &User, role_name: &str) -> laravel::Result<()> {
    let role = Role::query().filter(Role::name.eq(role_name)).first_or_fail().await?;

    user.roles().attach(role.id).await?;

    Ok(())
}

async fn admin() -> laravel::Result<User> {
    let admin = User::factory().create().await?;
    grant_role(&admin, catalog::ADMIN_ROLE).await?;

    Ok(admin)
}

#[laravel::test]
async fn registration_is_recorded_in_the_audit_log(app: Application) -> laravel::Result<()> {
    app.post("/register")
        .form([
            ("name", "Audit Tester"),
            ("email", "audit@example.com"),
            ("password", "password123"),
            ("password_confirmation", "password123"),
        ])
        .await
        .assert_redirect();

    let entry = AuditLog::query()
        .filter(AuditLog::action.eq("auth.registered"))
        .first_or_fail()
        .await?;

    assert_eq!(entry.actor_email.as_deref(), Some("audit@example.com"));
    assert_eq!(entry.actor_name.as_deref(), Some("Audit Tester"));
    assert!(entry.user_id.is_some());

    Ok(())
}

#[laravel::test]
async fn sign_in_and_sign_out_are_recorded(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await
        .assert_redirect();

    let login = AuditLog::query()
        .filter(AuditLog::action.eq("auth.login"))
        .first_or_fail()
        .await?;
    assert_eq!(login.actor_email.as_deref(), Some(user.email.as_str()));

    app.post("/logout").acting_as(&user).await.assert_redirect();

    let logout = AuditLog::query()
        .filter(AuditLog::action.eq("auth.logout"))
        .first_or_fail()
        .await?;
    assert_eq!(logout.actor_email.as_deref(), Some(user.email.as_str()));

    Ok(())
}

#[laravel::test]
async fn translation_overrides_are_recorded(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;

    app.post("/admin/translations")
        .acting_as(&admin)
        .form([("locale", "en"), ("key", "Dashboard"), ("value", "Home")])
        .await
        .assert_redirect();

    let entry = AuditLog::query()
        .filter(AuditLog::action.eq("translations.updated"))
        .first_or_fail()
        .await?;

    assert_eq!(entry.actor_email.as_deref(), Some(admin.email.as_str()));
    assert!(
        entry
            .description
            .as_deref()
            .is_some_and(|text| text.contains("Dashboard") && text.contains("(en)"))
    );

    Ok(())
}

#[laravel::test]
async fn guests_are_redirected_from_the_audit_log_page(app: Application) {
    app.get("/admin/audit-logs").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn customers_cannot_view_the_audit_log(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;
    grant_role(&customer, catalog::CUSTOMER_ROLE).await?;

    app.get("/admin/audit-logs")
        .acting_as(&customer)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn administrators_see_audit_entries_newest_first(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;

    app::support::audit::record(Some(&admin), "test.first", "First entry").await?;
    app::support::audit::record(None, "test.second", "Second entry").await?;

    app.get("/admin/audit-logs")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/AuditLogs")
        .equals("logs.0.action", "test.second")
        .equals("logs.0.actor_email", None::<String>)
        .equals("logs.1.action", "test.first")
        .equals("logs.1.actor_email", admin.email.clone())
        .equals("pagination.total", 2);

    Ok(())
}
