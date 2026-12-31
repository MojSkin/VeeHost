use app::models::{Role, User, Website, WebsiteEnvironmentVariable, WebsiteRuntimeSetting};
use app::support::permissions as catalog;
use laravel::testing::prelude::*;

async fn customer() -> laravel::Result<User> {
    let user = User::factory().create().await?;
    let role = Role::query()
        .filter(Role::name.eq(catalog::CUSTOMER_ROLE))
        .first_or_fail()
        .await?;
    user.roles().attach(role.id).await?;
    Ok(user)
}

async fn site(user: &User) -> laravel::Result<Website> {
    app_helper::create_site(user).await
}

// Small helper module so the tests share one website creation path.
mod app_helper {
    use app::models::{Tenant, User, Website};
    use laravel::model::create;

    pub async fn create_site(user: &User) -> laravel::Result<Website> {
        let tenant = create!(Tenant {
        parent_id: None,
            name: "Settings Tenant",
            slug: format!("settings-tenant-{}", user.id),
            owner_id: Some(user.id),
            status: "active",
        })
        .await?;

        create!(Website {
            tenant_id: tenant.id,
            owner_id: Some(user.id),
            name: "Settings Site",
            slug: format!("settings-site-{}", user.id),
            website_type: "static",
            document_root: "public",
            status: "pending",
        })
        .await
    }
}

#[laravel::test]
async fn environment_variables_are_saved_updated_and_removed(app: Application) -> laravel::Result<()> {
    let user = customer().await?;
    let site = site(&user).await?;

    app.post(format!("/websites/{}/environment-variables", site.id))
        .acting_as(&user)
        .form([("key", "APP_ENV"), ("value", "production")])
        .await
        .assert_redirect_to("/websites");

    let variable = WebsiteEnvironmentVariable::query()
        .filter(WebsiteEnvironmentVariable::website_id.eq(site.id))
        .first_or_fail()
        .await?;
    assert_eq!(variable.key, "APP_ENV");
    assert_eq!(variable.value.as_deref(), Some("production"));
    assert!(!variable.is_secret);

    app.post(format!("/websites/{}/environment-variables", site.id))
        .acting_as(&user)
        .form([("key", "APP_ENV"), ("value", "staging"), ("is_secret", "1")])
        .await
        .assert_redirect_to("/websites");

    let variable = WebsiteEnvironmentVariable::query()
        .filter(WebsiteEnvironmentVariable::website_id.eq(site.id))
        .first_or_fail()
        .await?;
    assert_eq!(variable.value.as_deref(), Some("staging"));
    assert!(variable.is_secret);

    app.post(format!("/environment-variables/{}/delete", variable.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/websites");

    assert_eq!(
        WebsiteEnvironmentVariable::query()
            .filter(WebsiteEnvironmentVariable::website_id.eq(site.id))
            .count()
            .await?,
        0
    );

    Ok(())
}

#[laravel::test]
async fn runtime_settings_are_saved_updated_and_validated(app: Application) -> laravel::Result<()> {
    let user = customer().await?;
    let site = site(&user).await?;

    app.post(format!("/websites/{}/runtime-settings", site.id))
        .acting_as(&user)
        .form([("key", "queue.workers"), ("value", "2")])
        .await
        .assert_redirect_to("/websites");

    let setting = WebsiteRuntimeSetting::query()
        .filter(WebsiteRuntimeSetting::website_id.eq(site.id))
        .first_or_fail()
        .await?;
    assert_eq!(setting.key, "queue.workers");
    assert_eq!(setting.value.as_deref(), Some("2"));

    app.post(format!("/websites/{}/runtime-settings", site.id))
        .acting_as(&user)
        .from("/websites")
        .form([("key", "BAD KEY")])
        .await
        .assert_redirect_back_with_errors(&["key"]);

    app.post(format!("/websites/{}/environment-variables", site.id))
        .acting_as(&user)
        .from("/websites")
        .form([("key", "lowercase")])
        .await
        .assert_redirect_back_with_errors(&["key"]);

    app.post(format!("/runtime-settings/{}/delete", setting.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/websites");

    assert_eq!(
        WebsiteRuntimeSetting::query()
            .filter(WebsiteRuntimeSetting::website_id.eq(site.id))
            .count()
            .await?,
        0
    );

    Ok(())
}

#[laravel::test]
async fn other_customers_cannot_change_website_settings(app: Application) -> laravel::Result<()> {
    let owner = customer().await?;
    let stranger = customer().await?;
    let site = site(&owner).await?;

    app.post(format!("/websites/{}/environment-variables", site.id))
        .acting_as(&stranger)
        .form([("key", "APP_ENV"), ("value", "production")])
        .await
        .assert_forbidden();

    app.post(format!("/websites/{}/runtime-settings", site.id))
        .acting_as(&stranger)
        .form([("key", "queue.workers"), ("value", "2")])
        .await
        .assert_forbidden();

    Ok(())
}
