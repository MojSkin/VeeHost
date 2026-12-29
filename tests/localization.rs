use app::models::{Role, Translation, User};
use app::support::locales;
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
        .has("currentLocale")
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

#[laravel::test]
async fn administrators_can_create_a_language_with_calendar_and_direction(app: Application) -> laravel::Result<()> {
    let user = admin().await?;

    app.post("/admin/translations/locale")
        .acting_as(&user)
        .form([
            ("code", "ku"),
            ("name", "Kurdish"),
            ("calendar", "jalali"),
            ("direction", "rtl"),
        ])
        .await
        .assert_redirect_to("/admin/translations?locale=ku");

    let name = Translation::query()
        .filter(Translation::locale.eq("ku") & Translation::key.eq("language_name"))
        .first_or_fail()
        .await?;
    assert_eq!(name.value, "Kurdish");

    let calendar = Translation::query()
        .filter(Translation::locale.eq("ku") & Translation::key.eq("calendar"))
        .first_or_fail()
        .await?;
    assert_eq!(calendar.value, "jalali");

    let direction = Translation::query()
        .filter(Translation::locale.eq("ku") & Translation::key.eq("direction"))
        .first_or_fail()
        .await?;
    assert_eq!(direction.value, "rtl");

    let available = locales::available().await?;
    let ku = available.iter().find(|locale| locale.code == "ku").expect("ku locale");
    assert_eq!(ku.name, "Kurdish");
    assert_eq!(ku.calendar, "jalali");
    assert_eq!(ku.direction, "rtl");

    Ok(())
}

#[laravel::test]
async fn administrators_can_edit_a_language_calendar_and_direction(app: Application) -> laravel::Result<()> {
    let user = admin().await?;

    app.post("/admin/translations/locale")
        .acting_as(&user)
        .form([
            ("code", "ku"),
            ("name", "Kurdish"),
            ("calendar", "jalali"),
            ("direction", "rtl"),
        ])
        .await
        .assert_redirect();

    app.post("/admin/translations/locale")
        .acting_as(&user)
        .form([
            ("code", "ku"),
            ("name", "Kurdish (edited)"),
            ("calendar", "gregorian"),
            ("direction", "ltr"),
        ])
        .await
        .assert_redirect_to("/admin/translations?locale=ku");

    let calendar = Translation::query()
        .filter(Translation::locale.eq("ku") & Translation::key.eq("calendar"))
        .first_or_fail()
        .await?;
    assert_eq!(calendar.value, "gregorian");

    let direction = Translation::query()
        .filter(Translation::locale.eq("ku") & Translation::key.eq("direction"))
        .first_or_fail()
        .await?;
    assert_eq!(direction.value, "ltr");

    let name = Translation::query()
        .filter(Translation::locale.eq("ku") & Translation::key.eq("language_name"))
        .first_or_fail()
        .await?;
    assert_eq!(name.value, "Kurdish (edited)");

    let available = locales::available().await?;
    let ku = available.iter().find(|locale| locale.code == "ku").expect("ku locale");
    assert_eq!(ku.calendar, "gregorian");
    assert_eq!(ku.direction, "ltr");
    assert_eq!(ku.name, "Kurdish (edited)");

    Ok(())
}

#[laravel::test]
async fn administrators_can_delete_a_language(app: Application) -> laravel::Result<()> {
    let user = admin().await?;

    app.post("/admin/translations/locale")
        .acting_as(&user)
        .form([
            ("code", "ku"),
            ("name", "Kurdish"),
            ("calendar", "jalali"),
            ("direction", "rtl"),
        ])
        .await
        .assert_redirect();

    app.post("/admin/translations/locale/delete")
        .acting_as(&user)
        .form([("code", "ku")])
        .await
        .assert_redirect_to("/admin/translations");

    assert!(
        Translation::query()
            .filter(Translation::locale.eq("ku"))
            .first()
            .await?
            .is_none()
    );

    let available = locales::available().await?;
    assert!(available.iter().all(|locale| locale.code != "ku"));

    Ok(())
}

#[laravel::test]
async fn invalid_language_calendar_and_direction_are_rejected(app: Application) -> laravel::Result<()> {
    let user = admin().await?;

    app.post("/admin/translations/locale")
        .acting_as(&user)
        .from("/admin/translations")
        .form([
            ("code", "ku"),
            ("name", "Kurdish"),
            ("calendar", "mayan"),
            ("direction", "rtl"),
        ])
        .await
        .assert_redirect_back_with_errors(&["calendar"]);

    app.post("/admin/translations/locale")
        .acting_as(&user)
        .from("/admin/translations")
        .form([
            ("code", "ku2"),
            ("name", "Kurdish2"),
            ("calendar", "gregorian"),
            ("direction", "sideways"),
        ])
        .await
        .assert_redirect_back_with_errors(&["direction"]);

    assert!(
        Translation::query()
            .filter(Translation::locale.eq("ku"))
            .first()
            .await?
            .is_none()
    );

    Ok(())
}
