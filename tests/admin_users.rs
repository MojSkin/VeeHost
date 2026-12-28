use app::models::{Role, User};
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
async fn guests_are_redirected_from_the_users_admin(app: Application) {
    app.get("/admin/users").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn customers_cannot_view_the_users_admin(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;
    grant_role(&customer, catalog::CUSTOMER_ROLE).await?;

    app.get("/admin/users").acting_as(&customer).await.assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn administrators_see_users_with_their_roles(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let member = User::factory().create().await?;
    grant_role(&member, catalog::CUSTOMER_ROLE).await?;

    app.get("/admin/users")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Users")
        .equals("filters.q", "")
        .equals("pagination.total", 2)
        .equals("pagination.currentPage", 1)
        .equals("pagination.lastPage", 1)
        .equals("users.0.email", member.email.clone())
        .equals("users.0.roles.0", "Customer");

    Ok(())
}

#[laravel::test]
async fn the_users_list_can_be_searched_by_name_or_email(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let target = User::factory().create().await?;
    User::factory().create().await?;

    app.get(format!("/admin/users?q={}", target.email))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("filters.q", target.email.clone())
        .equals("pagination.total", 1)
        .equals("users.0.email", target.email.clone());

    app.get("/admin/users?q=no-account-matches-this")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("pagination.total", 0)
        .has_count("users", 0);

    Ok(())
}

#[laravel::test]
async fn the_users_list_is_paginated(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;

    for _ in 0..15 {
        User::factory().create().await?;
    }

    app.get("/admin/users")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("pagination.total", 16)
        .equals("pagination.lastPage", 2)
        .equals("pagination.from", 1)
        .equals("pagination.to", 15)
        .has_count("users", 15);

    app.get("/admin/users?page=2")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("pagination.currentPage", 2)
        .equals("pagination.from", 16)
        .equals("pagination.to", 16)
        .has_count("users", 1);

    Ok(())
}
