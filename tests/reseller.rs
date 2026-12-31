use app::models::{Role, Tenant, User, Website};
use app::support::{hosting, permissions as catalog};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn grant_role(user: &User, role_name: &str) -> laravel::Result<()> {
    let role = Role::query().filter(Role::name.eq(role_name)).first_or_fail().await?;
    user.roles().attach(role.id).await?;
    Ok(())
}

async fn reseller() -> laravel::Result<User> {
    let user = User::factory().create().await?;
    grant_role(&user, catalog::RESELLER_ROLE).await?;
    Ok(user)
}

async fn customer() -> laravel::Result<User> {
    let user = User::factory().create().await?;
    grant_role(&user, catalog::CUSTOMER_ROLE).await?;
    Ok(user)
}

#[laravel::test]
async fn reseller_role_is_seeded_with_tenant_permissions(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let role = Role::query()
        .filter(Role::name.eq(catalog::RESELLER_ROLE))
        .first_or_fail()
        .await?;
    let permissions = role.permissions().get().await?;
    let names: Vec<&str> = permissions.iter().map(|permission| permission.name.as_str()).collect();

    assert!(names.contains(&catalog::RESELLER_VIEW));
    assert!(names.contains(&catalog::RESELLER_MANAGE));
    assert!(names.contains(&"websites.manage"));
    assert!(names.contains(&catalog::BILLING_MANAGE));

    let customer = Role::query()
        .filter(Role::name.eq(catalog::CUSTOMER_ROLE))
        .first_or_fail()
        .await?;
    let customer_permissions = customer.permissions().get().await?;
    assert!(
        !customer_permissions
            .iter()
            .any(|permission| permission.name == catalog::RESELLER_MANAGE)
    );

    Ok(())
}

#[laravel::test]
async fn resellers_create_and_manage_customer_tenants(app: Application) -> laravel::Result<()> {
    let owner = reseller().await?;
    let customer = customer().await?;

    let page = app.get("/reseller").acting_as(&owner).await.assert_inertia();
    assert_eq!(page.prop("tenants").and_then(|value| value.as_array().map(|rows| rows.len())), Some(0));

    app.post("/reseller/tenants")
        .acting_as(&owner)
        .from("/reseller")
        .form([
            ("name", "Acme Clients"),
            ("slug", "acme-clients"),
            ("owner_email", customer.email.as_str()),
        ])
        .await
        .assert_redirect_to("/reseller");

    let root = hosting::personal_tenant(&owner).await?;
    let tenant = Tenant::query()
        .with(Tenant::users)
        .filter(Tenant::slug.eq("acme-clients"))
        .first_or_fail()
        .await?;
    assert_eq!(tenant.parent_id, Some(root.id));
    assert_eq!(tenant.owner_id, Some(customer.id));
    assert!(tenant.users.iter().any(|member| member.id == customer.id));

    // A duplicate slug and an unknown owner are rejected.
    app.post("/reseller/tenants")
        .acting_as(&owner)
        .from("/reseller")
        .form([("name", "Duplicate"), ("slug", "acme-clients")])
        .await
        .assert_redirect_back_with_errors(&["slug"]);

    app.post("/reseller/tenants")
        .acting_as(&owner)
        .from("/reseller")
        .form([("name", "Ghost"), ("slug", "ghost"), ("owner_email", "missing@example.com")])
        .await
        .assert_redirect_back_with_errors(&["owner_email"]);

    let page = app.get("/reseller").acting_as(&owner).await.assert_inertia();
    assert_eq!(page.prop("tenants.0.name").and_then(|value| value.as_str()), Some("Acme Clients"));
    assert_eq!(
        page.prop("tenants.0.owner_email").and_then(|value| value.as_str()),
        Some(customer.email.as_str())
    );
    assert_eq!(page.prop("tenants.0.status").and_then(|value| value.as_str()), Some("active"));

    app.post(format!("/reseller/tenants/{}/suspend", tenant.id))
        .acting_as(&owner)
        .await
        .assert_redirect_to("/reseller");
    let tenant = Tenant::query().filter(Tenant::id.eq(tenant.id)).first_or_fail().await?;
    assert_eq!(tenant.status, "suspended");

    app.post(format!("/reseller/tenants/{}/activate", tenant.id))
        .acting_as(&owner)
        .await
        .assert_redirect_to("/reseller");
    let tenant = Tenant::query().filter(Tenant::id.eq(tenant.id)).first_or_fail().await?;
    assert_eq!(tenant.status, "active");

    Ok(())
}

#[laravel::test]
async fn resellers_access_child_tenant_websites_but_not_other_tenants(app: Application) -> laravel::Result<()> {
    let reseller_user = reseller().await?;
    let other_reseller = reseller().await?;
    let plain = customer().await?;

    let root = hosting::personal_tenant(&reseller_user).await?;
    let child = create!(Tenant {
        name: "Child Tenant",
        slug: "child-tenant",
        owner_id: Some(plain.id),
        parent_id: Some(root.id),
        status: "active",
    })
    .await?;

    let website = create!(Website {
        tenant_id: child.id,
        owner_id: Some(plain.id),
        name: "Child Site",
        slug: "child-site",
        primary_domain: None,
        website_type: "static",
        document_root: "public",
        status: "active",
    })
    .await?;

    // The reseller sees and manages the child tenant website.
    let page = app.get("/websites").acting_as(&reseller_user).await.assert_inertia();
    assert_eq!(page.prop("websites.0.id").and_then(|value| value.as_u64()), Some(website.id));

    app.post(format!("/websites/{}/sync", website.id))
        .acting_as(&reseller_user)
        .await
        .assert_redirect_to("/websites");

    // The owning customer also manages their website.
    app.post(format!("/websites/{}/sync", website.id))
        .acting_as(&plain)
        .await
        .assert_redirect_to("/websites");

    // Other resellers and plain customers cannot see or manage the website.
    let page = app.get("/websites").acting_as(&other_reseller).await.assert_inertia();
    assert_eq!(page.prop("websites.0.id").and_then(|value| value.as_u64()), None);

    app.post(format!("/websites/{}/sync", website.id))
        .acting_as(&other_reseller)
        .await
        .assert_forbidden();

    // Another reseller's customer tenant list is empty and they cannot change its status.
    app.post(format!("/reseller/tenants/{}/suspend", child.id))
        .acting_as(&other_reseller)
        .await
        .assert_forbidden();

    // A plain customer cannot open the reseller panel.
    app.get("/reseller").acting_as(&plain).await.assert_forbidden();
    app.post("/reseller/tenants")
        .acting_as(&plain)
        .form([("name", "Nope"), ("slug", "nope")])
        .await
        .assert_forbidden();

    Ok(())
}
