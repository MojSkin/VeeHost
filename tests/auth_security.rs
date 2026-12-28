use app::http::handlers::auth;
use app::models::User;
use laravel::auth::{ResetPasswordEmail, TwoFactorCredentials};
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_can_view_the_forgot_password_page(app: Application) {
    app.get("/forgot-password")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Auth/ForgotPassword");
}

#[laravel::test]
async fn users_can_request_a_password_reset_link(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;

    app.post("/forgot-password")
        .form([("email", user.email.as_str())])
        .await
        .assert_redirect_to("/forgot-password");

    mail.assert_queued_to::<ResetPasswordEmail>(&user.email);

    Ok(())
}

#[laravel::test]
async fn unknown_emails_get_the_same_forgot_password_response(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    app.post("/forgot-password")
        .form([("email", "nobody@example.com")])
        .await
        .assert_redirect_to("/forgot-password")
        .assert_session_has("status", "If that email has an account, we've sent it a reset link.");

    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn users_can_reset_their_password_with_a_valid_token(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;

    app.post("/forgot-password")
        .form([("email", user.email.as_str())])
        .await;

    let emails = mail.queued::<ResetPasswordEmail>();
    let token = emails[0].mailable().token.clone();

    app.get(format!("/reset-password/{token}?email={}", user.email))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Auth/ResetPassword");

    app.post("/reset-password")
        .form([
            ("token", token.as_str()),
            ("email", user.email.as_str()),
            ("password", "a-brand-new-password"),
            ("password_confirmation", "a-brand-new-password"),
        ])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn password_reset_rejects_an_invalid_token(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/reset-password")
        .from("/forgot-password")
        .form([
            ("token", "not-a-real-token"),
            ("email", user.email.as_str()),
            ("password", "a-brand-new-password"),
            ("password_confirmation", "a-brand-new-password"),
        ])
        .await
        .assert_invalid(&["email"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn login_asks_for_a_second_factor_when_enabled(app: Application) -> laravel::Result<()> {
    let credentials = TwoFactorCredentials::generate()?;
    let user = create!(User::factory() {
        password: "password",
        two_factor: &credentials,
    })
    .await?;

    let response = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await;

    response.assert_redirect_to("/two-factor-challenge").assert_guest();

    app.get("/two-factor-challenge")
        .with_cookies_from(&response)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Auth/TwoFactorChallenge");

    app.post("/two-factor-challenge")
        .form([("code", "000000")])
        .with_cookies_from(&response)
        .await
        .assert_invalid(&["code"])
        .assert_guest();

    app.post("/two-factor-challenge")
        .with_cookies_from(&response)
        .form([("code", credentials.current_code())])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn the_challenge_page_redirects_to_login_without_a_pending_login(app: Application) {
    app.get("/two-factor-challenge")
        .await
        .assert_redirect_to_route(auth::show_login, ());
}

#[laravel::test]
async fn security_settings_require_password_confirmation(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/settings/security")
        .acting_as(&user)
        .await
        .assert_redirect_to("/confirm-password");

    app.get("/settings/security")
        .acting_as(&user)
        .password_confirmed()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Security")
        .has("twoFactorEnabled")
        .has("setup")
        .has("recoveryCodes");

    Ok(())
}

#[laravel::test]
async fn users_can_confirm_their_password(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/confirm-password")
        .acting_as(&user)
        .form([("password", "wrong-password")])
        .await
        .assert_invalid(&["password"]);

    app.post("/confirm-password")
        .acting_as(&user)
        .form([("password", "password")])
        .await
        .assert_redirect_to("/dashboard");

    Ok(())
}

#[laravel::test]
async fn users_can_enable_two_factor_authentication(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let setup = app
        .post("/settings/two-factor")
        .acting_as(&user)
        .password_confirmed()
        .await;

    app.get("/settings/security")
        .acting_as(&user)
        .password_confirmed()
        .with_cookies_from(&setup)
        .await
        .assert_ok()
        .assert_inertia()
        .has("setup.qrCode")
        .has("setup.key");

    app.post("/settings/two-factor/confirm")
        .acting_as(&user)
        .password_confirmed()
        .with_cookies_from(&setup)
        .form([("code", "000000")])
        .await
        .assert_invalid(&["code"]);

    let confirm = app
        .post("/settings/two-factor")
        .acting_as(&user)
        .password_confirmed()
        .await;

    app.post("/settings/two-factor/confirm")
        .acting_as(&user)
        .password_confirmed()
        .with_cookies_from(&confirm)
        .form([("code", confirm.two_factor_code())])
        .await
        .assert_redirect();

    assert!(User::find_or_fail(user.id).await?.has_two_factor());

    Ok(())
}

#[laravel::test]
async fn users_can_change_their_password(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/settings/password")
        .acting_as(&user)
        .password_confirmed()
        .form([
            ("current_password", "wrong-password"),
            ("password", "new-secret-password"),
            ("password_confirmation", "new-secret-password"),
        ])
        .await
        .assert_invalid(&["current_password"]);

    app.post("/settings/password")
        .acting_as(&user)
        .password_confirmed()
        .form([
            ("current_password", "password"),
            ("password", "new-secret-password"),
            ("password_confirmation", "new-secret-password"),
        ])
        .await
        .assert_redirect();

    app.post("/login")
        .from("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await
        .assert_invalid(&["email"]);

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "new-secret-password")])
        .await
        .assert_redirect_to("/dashboard");

    Ok(())
}

#[laravel::test]
async fn users_can_sign_out_their_other_devices(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/settings/other-devices/logout")
        .acting_as(&user)
        .password_confirmed()
        .form([("password", "wrong-password")])
        .await
        .assert_invalid(&["password"]);

    app.post("/settings/other-devices/logout")
        .acting_as(&user)
        .password_confirmed()
        .form([("password", "password")])
        .await
        .assert_redirect();

    Ok(())
}
