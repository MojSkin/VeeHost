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
async fn administrators_create_update_and_delete_users(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let customer = User::factory().create().await?;
    grant_role(&customer, catalog::CUSTOMER_ROLE).await?;

    // Customers cannot create, update or delete users.
    app.post("/admin/users")
        .acting_as(&customer)
        .form([
            ("name", "Blocked"),
            ("email", "blocked@example.com"),
            ("password", "correct-horse-battery"),
        ])
        .await
        .assert_forbidden();

    // Validation rejects a bad email, missing password and bad password policy.
    app.post("/admin/users")
        .acting_as(&admin)
        .from("/admin/users")
        .form([("name", "New User"), ("email", "not-an-email"), ("password", "correct-horse-battery")])
        .await
        .assert_redirect_back_with_errors(&["email"]);
    app.post("/admin/users")
        .acting_as(&admin)
        .from("/admin/users")
        .form([("name", "New User"), ("email", "new@example.com")])
        .await
        .assert_redirect_back_with_errors(&["password"]);
    app.post("/admin/users")
        .acting_as(&admin)
        .from("/admin/users")
        .form([("name", "New User"), ("email", "new@example.com"), ("password", "short")])
        .await
        .assert_redirect_back_with_errors(&["password"]);
    app.post("/admin/users")
        .acting_as(&admin)
        .from("/admin/users")
        .form([
            ("name", "New User"),
            ("email", customer.email.as_str()),
            ("password", "correct-horse-battery"),
        ])
        .await
        .assert_redirect_back_with_errors(&["email"]);

    // Create a user with the customer role via the admin form.
    app.post("/admin/users")
        .acting_as(&admin)
        .form([
            ("name", "New User"),
            ("email", "NewUser@Example.com"),
            ("password", "correct-horse-battery"),
            ("roles[]", catalog::CUSTOMER_ROLE),
        ])
        .await
        .assert_redirect_to("/admin/users");

    let created = User::query()
        .with(User::roles)
        .filter(User::email.eq("newuser@example.com"))
        .first_or_fail()
        .await?;
    assert_eq!(created.name, "New User");
    assert!(created.roles.iter().any(|role| role.name == catalog::CUSTOMER_ROLE));

    // The created account can sign in with the password set by the admin.
    app.post("/login")
        .form([("email", "newuser@example.com"), ("password", "correct-horse-battery")])
        .await
        .assert_redirect_to("/dashboard");

    let page = app.get("/admin/users").acting_as(&admin).await.assert_ok().assert_inertia();
    assert_eq!(page.prop("canManage").and_then(|value| value.as_bool()), Some(true));
    assert_eq!(page.prop("currentUserId").and_then(|value| value.as_u64()), Some(admin.id));
    assert!(page.prop("roles").and_then(|value| value.as_array()).is_some_and(|roles| roles.iter().any(|role| role["name"].as_str() == Some(catalog::CUSTOMER_ROLE))));

    // Update the user: change name, email, password and roles.
    app.post(format!("/admin/users/{}/update", created.id))
        .acting_as(&admin)
        .form([
            ("name", "Updated User"),
            ("email", "updated@example.com"),
            ("password", "new-correct-horse-battery"),
            ("roles[]", catalog::RESELLER_ROLE),
            ("roles[]", catalog::CUSTOMER_ROLE),
        ])
        .await
        .assert_redirect_to("/admin/users");

    let updated = User::query()
        .with(User::roles)
        .filter(User::id.eq(created.id))
        .first_or_fail()
        .await?;
    assert_eq!(updated.name, "Updated User");
    assert_eq!(updated.email, "updated@example.com");
    assert_eq!(updated.roles.len(), 2);
    assert!(updated.roles.iter().any(|role| role.name == catalog::RESELLER_ROLE));
    assert!(updated.roles.iter().any(|role| role.name == catalog::CUSTOMER_ROLE));

    app.post("/login")
        .form([("email", "updated@example.com"), ("password", "new-correct-horse-battery")])
        .await
        .assert_redirect_to("/dashboard");

    // Updating without a password keeps the existing password.
    app.post(format!("/admin/users/{}/update", created.id))
        .acting_as(&admin)
        .form([
            ("name", "Updated User"),
            ("email", "updated@example.com"),
            ("roles[]", catalog::CUSTOMER_ROLE),
        ])
        .await
        .assert_redirect_to("/admin/users");
    let updated = User::query()
        .with(User::roles)
        .filter(User::id.eq(created.id))
        .first_or_fail()
        .await?;
    assert_eq!(updated.roles.len(), 1);
    assert_eq!(updated.roles[0].name, catalog::CUSTOMER_ROLE);
    app.post("/login")
        .form([("email", "updated@example.com"), ("password", "new-correct-horse-battery")])
        .await
        .assert_redirect_to("/dashboard");

    // Unknown users return 404.
    app.post("/admin/users/999999/update")
        .acting_as(&admin)
        .form([("name", "Ghost"), ("email", "ghost@example.com")])
        .await
        .assert_not_found();
    app.post("/admin/users/999999/delete")
        .acting_as(&admin)
        .await
        .assert_not_found();

    // Admins cannot delete themselves.
    app.post(format!("/admin/users/{}/delete", admin.id))
        .acting_as(&admin)
        .from("/admin/users")
        .await
        .assert_redirect_back_with_errors(&["user"]);
    assert!(User::query().filter(User::id.eq(admin.id)).first().await?.is_some());

    // The last super administrator cannot lose the role or be deleted by another admin.
    let super_admin = User::factory().create().await?;
    grant_role(&super_admin, catalog::SUPER_ADMIN_ROLE).await?;
    app.post(format!("/admin/users/{}/update", super_admin.id))
        .acting_as(&admin)
        .from("/admin/users")
        .form([("name", super_admin.name.as_str()), ("email", super_admin.email.as_str())])
        .await
        .assert_redirect_back_with_errors(&["roles"]);
    app.post(format!("/admin/users/{}/delete", super_admin.id))
        .acting_as(&admin)
        .from("/admin/users")
        .await
        .assert_redirect_back_with_errors(&["user"]);
    assert!(User::query().filter(User::id.eq(super_admin.id)).first().await?.is_some());

    // Delete the created user.
    app.post(format!("/admin/users/{}/delete", created.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/users");
    assert!(User::query().filter(User::id.eq(created.id)).first().await?.is_none());

    Ok(())
}

#[laravel::test]
async fn admin_user_seeder_grants_super_admin(app: Application) -> laravel::Result<()> {
    let _ = app;
    app::seeders::admin_user().await?;

    let user = User::query()
        .with(User::roles)
        .filter(User::email.eq("mojtaba.meskin@gmail.com"))
        .first_or_fail()
        .await?;
    assert!(
        user.roles
            .iter()
            .any(|role| role.name == catalog::SUPER_ADMIN_ROLE),
        "seeded admin user must have the super_admin role"
    );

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
