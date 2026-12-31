use app::models::{Role, Tenant, User, Website};
use app::support::{hosting, permissions as catalog};
use laravel::model::{create, update};
use laravel::testing::prelude::*;

async fn grant_role(user: &User, role_name: &str) -> laravel::Result<()> {
    let role = Role::query().filter(Role::name.eq(role_name)).first_or_fail().await?;
    user.roles().attach(role.id).await?;
    Ok(())
}

async fn user_with_role(role_name: &str) -> laravel::Result<User> {
    let user = User::factory().create().await?;
    grant_role(&user, role_name).await?;
    Ok(user)
}

#[laravel::test]
async fn suspended_tenant_blocks_login_and_website_management(app: Application) -> laravel::Result<()> {
    let reseller = user_with_role(catalog::RESELLER_ROLE).await?;
    let customer = user_with_role(catalog::CUSTOMER_ROLE).await?;
    let admin = user_with_role(catalog::ADMIN_ROLE).await?;

    app.post("/reseller/tenants")
        .acting_as(&reseller)
        .form([
            ("name", "Suspended Client"),
            ("slug", "suspended-client"),
            ("owner_email", customer.email.as_str()),
        ])
        .await
        .assert_redirect_to("/reseller");

    let tenant = Tenant::query()
        .filter(Tenant::slug.eq("suspended-client"))
        .first_or_fail()
        .await?;

    let website = create!(Website {
        tenant_id: tenant.id,
        owner_id: Some(customer.id),
        name: "Suspended Site",
        slug: "suspended-site",
        primary_domain: None::<String>,
        website_type: "static",
        document_root: "public",
        status: "active",
    })
    .await?;

    // While active, the reseller and the owner can manage the website and the owner can sign in.
    app.get("/websites").acting_as(&reseller).await.assert_inertia().has_count("websites", 1);
    app.post(format!("/websites/{}/sync", website.id))
        .acting_as(&customer)
        .await
        .assert_redirect_to("/websites");
    app.post("/login")
        .form([("email", customer.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_to("/dashboard");

    // The reseller suspends the tenant.
    app.post(format!("/reseller/tenants/{}/suspend", tenant.id))
        .acting_as(&reseller)
        .await
        .assert_redirect_to("/reseller");

    // The customer cannot sign in while suspended.
    app.post("/login")
        .from("/login")
        .form([("email", customer.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_back_with_errors(&["email"])
        .assert_guest();

    // The customer cannot see or manage websites in the suspended tenant.
    app.get("/websites")
        .acting_as(&customer)
        .await
        .assert_inertia()
        .has_count("websites", 0);
    app.post(format!("/websites/{}/sync", website.id))
        .acting_as(&customer)
        .await
        .assert_forbidden();
    app.post(format!("/websites/{}/update", website.id))
        .acting_as(&customer)
        .form([
            ("name", "Changed"),
            ("website_type", "static"),
            ("document_root", "public"),
        ])
        .await
        .assert_forbidden();
    app.post(format!("/websites/{}/delete", website.id))
        .acting_as(&customer)
        .await
        .assert_forbidden();
    app.get(format!("/websites/{}/backups", website.id))
        .acting_as(&customer)
        .await
        .assert_forbidden();
    app.post("/websites")
        .acting_as(&customer)
        .form([
            ("name", "New Site"),
            ("website_type", "static"),
            ("document_root", "public"),
        ])
        .await
        .assert_forbidden();

    // The reseller cannot manage websites in the suspended tenant either.
    app.get("/websites").acting_as(&reseller).await.assert_inertia().has_count("websites", 0);
    app.post(format!("/websites/{}/sync", website.id))
        .acting_as(&reseller)
        .await
        .assert_forbidden();

    // Platform admins keep access so they can inspect or repair the suspended tenant.
    app.get("/websites")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("websites", 1);
    app.post(format!("/websites/{}/sync", website.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/websites");

    // Reactivating the tenant restores login and management.
    app.post(format!("/reseller/tenants/{}/activate", tenant.id))
        .acting_as(&reseller)
        .await
        .assert_redirect_to("/reseller");
    app.post("/login")
        .form([("email", customer.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_to("/dashboard");
    app.get("/websites")
        .acting_as(&customer)
        .await
        .assert_inertia()
        .has_count("websites", 1);
    app.post(format!("/websites/{}/sync", website.id))
        .acting_as(&customer)
        .await
        .assert_redirect_to("/websites");

    Ok(())
}

#[laravel::test]
async fn suspended_personal_tenant_blocks_owner_and_members(app: Application) -> laravel::Result<()> {
    let owner = user_with_role(catalog::CUSTOMER_ROLE).await?;
    let member = user_with_role(catalog::CUSTOMER_ROLE).await?;

    let tenant = hosting::personal_tenant(&owner).await?;
    tenant.users().attach_missing([member.id]).await?;

    let mut tenant = Tenant::query()
        .filter(Tenant::id.eq(tenant.id))
        .first_or_fail()
        .await?;
    update!(tenant { status: "suspended" }).await?;

    app.post("/login")
        .from("/login")
        .form([("email", owner.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_back_with_errors(&["email"])
        .assert_guest();
    app.post("/login")
        .from("/login")
        .form([("email", member.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_back_with_errors(&["email"])
        .assert_guest();

    update!(tenant { status: "active" }).await?;

    app.post("/login")
        .form([("email", owner.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_to("/dashboard");
    app.post("/login")
        .form([("email", member.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_to("/dashboard");

    Ok(())
}
