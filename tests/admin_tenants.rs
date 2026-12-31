use app::models::{Role, Tenant, User};
use app::support::permissions as catalog;
use laravel::model::create;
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

async fn customer() -> laravel::Result<User> {
    let user = User::factory().create().await?;
    grant_role(&user, catalog::CUSTOMER_ROLE).await?;
    Ok(user)
}

#[laravel::test]
async fn guests_are_redirected_from_the_tenants_admin(app: Application) {
    app.get("/admin/tenants").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn customers_cannot_view_the_tenants_admin(app: Application) -> laravel::Result<()> {
    let customer = customer().await?;
    app.get("/admin/tenants")
        .acting_as(&customer)
        .await
        .assert_forbidden();
    Ok(())
}

#[laravel::test]
async fn administrators_can_add_and_remove_tenant_members(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let member = User::factory().create().await?;

    let tenant = create!(Tenant {
        parent_id: None,
        name: "Acme",
        slug: "acme",
        owner_id: Some(admin.id),
        status: "active",
    })
    .await?;

    app.post(format!("/admin/tenants/{}/users", tenant.id))
        .acting_as(&admin)
        .from("/admin/tenants")
        .form([("identifier", &member.email)])
        .await
        .assert_redirect_to("/admin/tenants");

    let tenant = Tenant::query()
        .filter(Tenant::id.eq(tenant.id))
        .with(Tenant::users)
        .first_or_fail()
        .await?;
    assert!(tenant.users.iter().any(|user| user.id == member.id));

    app.post(format!("/admin/tenants/{}/users/{}/delete", tenant.id, member.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/tenants");

    let tenant = Tenant::query()
        .filter(Tenant::id.eq(tenant.id))
        .with(Tenant::users)
        .first_or_fail()
        .await?;
    assert!(!tenant.users.iter().any(|user| user.id == member.id));

    Ok(())
}

#[laravel::test]
async fn adding_a_missing_user_returns_a_validation_error(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;

    let tenant = create!(Tenant {
        parent_id: None,
        name: "Acme",
        slug: "acme-missing",
        owner_id: Some(admin.id),
        status: "active",
    })
    .await?;

    app.post(format!("/admin/tenants/{}/users", tenant.id))
        .acting_as(&admin)
        .from("/admin/tenants")
        .form([("identifier", "nobody@example.com")])
        .await
        .assert_redirect_back_with_errors(&["identifier"]);

    Ok(())
}

#[laravel::test]
async fn adding_a_duplicate_member_returns_a_validation_error(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let member = User::factory().create().await?;

    let tenant = create!(Tenant {
        parent_id: None,
        name: "Acme",
        slug: "acme-duplicate",
        owner_id: Some(admin.id),
        status: "active",
    })
    .await?;

    app.post(format!("/admin/tenants/{}/users", tenant.id))
        .acting_as(&admin)
        .form([("identifier", &member.email)])
        .await
        .assert_redirect_to("/admin/tenants");

    app.post(format!("/admin/tenants/{}/users", tenant.id))
        .acting_as(&admin)
        .from("/admin/tenants")
        .form([("identifier", &member.email)])
        .await
        .assert_redirect_back_with_errors(&["identifier"]);

    Ok(())
}

#[laravel::test]
async fn removing_a_non_member_returns_not_found(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let stranger = User::factory().create().await?;

    let tenant = create!(Tenant {
        parent_id: None,
        name: "Acme",
        slug: "acme-remove",
        owner_id: Some(admin.id),
        status: "active",
    })
    .await?;

    app.post(format!("/admin/tenants/{}/users/{}/delete", tenant.id, stranger.id))
        .acting_as(&admin)
        .await
        .assert_status(404);

    Ok(())
}

#[laravel::test]
async fn customers_cannot_manage_tenant_members(app: Application) -> laravel::Result<()> {
    let customer = customer().await?;
    let member = User::factory().create().await?;

    let tenant = create!(Tenant {
        parent_id: None,
        name: "Acme",
        slug: "acme-isolation",
        owner_id: None,
        status: "active",
    })
    .await?;

    app.post(format!("/admin/tenants/{}/users", tenant.id))
        .acting_as(&customer)
        .form([("identifier", &member.email)])
        .await
        .assert_forbidden();

    app.post(format!("/admin/tenants/{}/users/{}/delete", tenant.id, member.id))
        .acting_as(&customer)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn adding_a_member_to_a_missing_tenant_returns_not_found(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let member = User::factory().create().await?;

    app.post("/admin/tenants/999999/users")
        .acting_as(&admin)
        .form([("identifier", &member.email)])
        .await
        .assert_status(404);

    Ok(())
}

#[laravel::test]
async fn removing_a_member_from_a_missing_tenant_returns_not_found(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let member = User::factory().create().await?;

    app.post(format!("/admin/tenants/999999/users/{}/delete", member.id))
        .acting_as(&admin)
        .await
        .assert_status(404);

    Ok(())
}
