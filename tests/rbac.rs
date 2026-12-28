use app::models::{Role, User};
use app::support::permissions as catalog;
use laravel::testing::prelude::*;

async fn grant_role(user: &User, role_name: &str) -> laravel::Result<()> {
    let role = Role::query().filter(Role::name.eq(role_name)).first_or_fail().await?;

    user.roles().attach(role.id).await?;

    Ok(())
}

#[laravel::test]
async fn the_roles_seeder_creates_roles_permissions_and_is_idempotent(app: Application) -> laravel::Result<()> {
    let first = Role::query().count().await?;

    app.seed(app::seeders::roles).await;

    let second = Role::query().count().await?;
    let admin = Role::query()
        .filter(Role::name.eq(catalog::ADMIN_ROLE))
        .first_or_fail()
        .await?;
    let admin_permissions = admin.permissions().get().await?;

    assert_eq!(first, second);
    assert!(admin_permissions.len() == catalog::CATALOG.len());

    Ok(())
}

#[laravel::test]
async fn guests_are_not_allowed_in_the_admin_panel(app: Application) {
    app.get("/admin").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn users_without_an_admin_role_cannot_open_the_admin_panel(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    grant_role(&user, catalog::CUSTOMER_ROLE).await?;

    app.get("/admin").acting_as(&user).await.assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn administrators_can_open_the_admin_panel(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    grant_role(&user, catalog::ADMIN_ROLE).await?;

    app.get("/admin")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Dashboard")
        .has("metrics.users")
        .has("metrics.roles")
        .has("permissions");

    Ok(())
}

#[laravel::test]
async fn admin_access_follows_the_permission_not_the_role_name(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let role = Role::query()
        .filter(Role::name.eq(catalog::CUSTOMER_ROLE))
        .first_or_fail()
        .await?;
    let permission = app::models::Permission::query()
        .filter(app::models::Permission::name.eq(catalog::ADMIN_ACCESS))
        .first_or_fail()
        .await?;

    role.permissions().attach(permission.id).await?;
    user.roles().attach(role.id).await?;

    app.get("/admin").acting_as(&user).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn shared_auth_props_list_the_permissions_of_the_signed_in_user(app: Application) -> laravel::Result<()> {
    let admin = User::factory().create().await?;
    grant_role(&admin, catalog::ADMIN_ROLE).await?;

    let page = app.get("/dashboard").acting_as(&admin).await.assert_inertia();

    page.has("auth.permissions");

    Ok(())
}
