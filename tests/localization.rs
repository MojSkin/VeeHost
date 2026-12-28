use app::models::{Role, Translation, User};
use app::support::permissions as catalog;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn admin() -> laravel::Result<User> {
    let user = User::factory().create().await?;
    let role = Role::query()
        .filter(Role::name.eq(catalog::ADMIN_ROLE))
        .first_or_fail()
        .await?;

    user.roles().attach(role.id).await?;

    Ok(user)
}

#[laravel::test]
async fn english_is_the_default_locale_with_shared_translations(app: Application) {
    app.get("/login")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Auth/Login")
        .has("locale")
        .has("direction")
        .has("locales")
        .has("translations")
        .has("translations.Sign in");
}

#[laravel::test]
async fn available_locales_include_file_locales_with_a_display_name(app: Application) {
    let page = app.get("/login").await.assert_inertia();

    page.has("locales.0.code")
        .has("locales.0.name")
        .has("locales.0.direction");
}

#[laravel::test]
async fn users_can_switch_language_and_it_is_saved_to_their_account(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Translation {
        locale: "fa",
        key: "language_name",
        value: "فارسی",
    })
    .await?;

    let response = app.post("/locale").acting_as(&user).form([("locale", "fa")]).await;

    response.assert_redirect();

    assert_eq!(User::find_or_fail(user.id).await?.locale.as_deref(), Some("fa"));

    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .has("locale")
        .has("direction")
        .has("locales.1.code")
        .has("locales.1.direction");

    Ok(())
}

#[laravel::test]
async fn unsupported_locales_are_rejected(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/locale")
        .acting_as(&user)
        .from("/dashboard")
        .form([("locale", "xx-not-real")])
        .await
        .assert_invalid(&["locale"]);

    assert_eq!(User::find_or_fail(user.id).await?.locale, None);

    Ok(())
}

#[laravel::test]
async fn guests_can_switch_language_in_their_session(app: Application) -> laravel::Result<()> {
    let response = app.post("/locale").form([("locale", "en")]).await;

    response.assert_redirect();

    app.get("/login")
        .with_cookies_from(&response)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Auth/Login");

    Ok(())
}

#[laravel::test]
async fn guests_are_redirected_from_the_translations_admin(app: Application) {
    app.get("/admin/translations").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn customers_cannot_open_the_translations_admin(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/admin/translations").acting_as(&user).await.assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn administrators_can_view_and_save_translation_overrides(app: Application) -> laravel::Result<()> {
    let user = admin().await?;

    app.get("/admin/translations")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Translations")
        .has("locales")
        .has("locale")
        .has("entries");

    app.post("/admin/translations")
        .acting_as(&user)
        .form([("locale", "en"), ("key", "Dashboard"), ("value", "Control panel")])
        .await
        .assert_redirect_to("/admin/translations?locale=en");

    let stored = Translation::query()
        .filter(Translation::locale.eq("en") & Translation::key.eq("Dashboard"))
        .first_or_fail()
        .await?;
    assert_eq!(stored.value, "Control panel");

    app.post("/admin/translations/remove")
        .acting_as(&user)
        .form([("locale", "en"), ("key", "Dashboard")])
        .await
        .assert_redirect_to("/admin/translations?locale=en");

    assert!(
        Translation::query()
            .filter(Translation::locale.eq("en") & Translation::key.eq("Dashboard"))
            .first()
            .await?
            .is_none()
    );

    Ok(())
}
