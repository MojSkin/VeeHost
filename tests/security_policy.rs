use app::models::{Role, User};
use app::support::{permissions as catalog, settings};
use laravel::testing::prelude::*;

async fn admin() -> laravel::Result<User> {
    let user = User::factory().create().await?;
    let role = Role::query().filter(Role::name.eq(catalog::ADMIN_ROLE)).first_or_fail().await?;
    user.roles().attach(role.id).await?;
    Ok(user)
}

async fn customer() -> laravel::Result<User> {
    let user = User::factory().create().await?;
    let role = Role::query()
        .filter(Role::name.eq(catalog::CUSTOMER_ROLE))
        .first_or_fail()
        .await?;
    user.roles().attach(role.id).await?;
    Ok(user)
}

#[laravel::test]
async fn admins_update_the_password_policy_and_others_cannot(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let customer = customer().await?;

    app.get("/admin/security").acting_as(&customer).await.assert_forbidden();
    app.post("/admin/security")
        .acting_as(&customer)
        .form([("min_length", "10"), ("require_letter", "1"), ("require_number", "0")])
        .await
        .assert_forbidden();

    let page = app.get("/admin/security").acting_as(&admin).await.assert_inertia();
    assert_eq!(page.prop("policy.min_length").and_then(|value| value.as_i64()), Some(8));
    assert_eq!(page.prop("policy.require_letter").and_then(|value| value.as_bool()), Some(true));
    assert_eq!(page.prop("policy.require_number").and_then(|value| value.as_bool()), Some(false));
    assert_eq!(page.prop("canManage").and_then(|value| value.as_bool()), Some(true));

    app.post("/admin/security")
        .acting_as(&admin)
        .from("/admin/security")
        .form([("min_length", "4"), ("require_letter", "1"), ("require_number", "0")])
        .await
        .assert_redirect_back_with_errors(&["min_length"]);

    app.post("/admin/security")
        .acting_as(&admin)
        .form([("min_length", "12"), ("require_letter", "1"), ("require_number", "1")])
        .await
        .assert_redirect_to("/admin/security");

    let policy = settings::password_policy().await?;
    assert_eq!(policy.min_length, 12);
    assert!(policy.require_letter);
    assert!(policy.require_number);

    let page = app.get("/admin/security").acting_as(&admin).await.assert_inertia();
    assert_eq!(page.prop("policy.min_length").and_then(|value| value.as_i64()), Some(12));
    assert_eq!(page.prop("policy.require_number").and_then(|value| value.as_bool()), Some(true));

    Ok(())
}

#[laravel::test]
async fn registration_enforces_the_configured_password_policy(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;

    app.post("/admin/security")
        .acting_as(&admin)
        .form([("min_length", "12"), ("require_letter", "1"), ("require_number", "1")])
        .await
        .assert_redirect_to("/admin/security");

    // No number.
    app.post("/register")
        .from("/register")
        .form([
            ("name", "Policy One"),
            ("email", "policy-one@example.com"),
            ("password", "abcdefghijklm"),
            ("password_confirmation", "abcdefghijklm"),
        ])
        .await
        .assert_redirect_back_with_errors(&["password"]);

    // Too short.
    app.post("/register")
        .from("/register")
        .form([
            ("name", "Policy Two"),
            ("email", "policy-two@example.com"),
            ("password", "abcdefghij1"),
            ("password_confirmation", "abcdefghij1"),
        ])
        .await
        .assert_redirect_back_with_errors(&["password"]);

    // Meets the policy.
    app.post("/register")
        .form([
            ("name", "Policy Three"),
            ("email", "policy-three@example.com"),
            ("password", "abcdefghijkl1"),
            ("password_confirmation", "abcdefghijkl1"),
        ])
        .await
        .assert_redirect_to("/dashboard");

    assert!(
        User::query()
            .filter(User::email.eq("policy-three@example.com"))
            .first()
            .await?
            .is_some()
    );

    // Relax the policy again and register with a shorter password.
    app.post("/admin/security")
        .acting_as(&admin)
        .form([("min_length", "8"), ("require_letter", "1"), ("require_number", "0")])
        .await
        .assert_redirect_to("/admin/security");

    app.post("/register")
        .form([
            ("name", "Policy Four"),
            ("email", "policy-four@example.com"),
            ("password", "abcdefgh"),
            ("password_confirmation", "abcdefgh"),
        ])
        .await
        .assert_redirect_to("/dashboard");

    Ok(())
}
