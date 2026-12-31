use app::models::{Node, NodeJob, Role, Tenant, User, Website, WebsiteWebServerConfig};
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

#[laravel::test]
async fn suspending_tenant_serves_503_and_activation_restores_website_config(app: Application) -> laravel::Result<()> {
    let reseller = user_with_role(catalog::RESELLER_ROLE).await?;
    let customer = user_with_role(catalog::CUSTOMER_ROLE).await?;
    let node = create!(Node {
        name: "suspension-node",
        hostname: Some("node.example.com".to_owned()),
        ip_address: Some("203.0.113.20".to_owned()),
        status: "online",
        last_seen_at: Some(laravel::now()),
    })
    .await?;

    app.post("/reseller/tenants")
        .acting_as(&reseller)
        .form([
            ("name", "Site Client"),
            ("slug", "site-client"),
            ("owner_email", customer.email.as_str()),
        ])
        .await
        .assert_redirect_to("/reseller");
    let tenant = Tenant::query()
        .filter(Tenant::slug.eq("site-client"))
        .first_or_fail()
        .await?;

    let website = create!(Website {
        tenant_id: tenant.id,
        owner_id: Some(customer.id),
        node_id: Some(node.id),
        name: "Client Site",
        slug: "client-site",
        primary_domain: Some("client.example.com".to_owned()),
        website_type: "php",
        document_root: "public",
        status: "active",
        php_version: Some("8.3".to_owned()),
    })
    .await?;

    app.post(format!("/websites/{}/sync", website.id))
        .acting_as(&customer)
        .await
        .assert_redirect_to("/websites");
    let active_config = WebsiteWebServerConfig::query()
        .filter(WebsiteWebServerConfig::website_id.eq(website.id) & WebsiteWebServerConfig::engine.eq("nginx"))
        .first_or_fail()
        .await?;
    assert!(active_config.config.contains("try_files $uri $uri/ /index.php?$query_string;"));
    assert!(!active_config.config.contains("return 503;"));

    app.post(format!("/reseller/tenants/{}/suspend", tenant.id))
        .acting_as(&reseller)
        .await
        .assert_redirect_to("/reseller");

    let website = Website::query()
        .filter(Website::id.eq(website.id))
        .first_or_fail()
        .await?;
    assert_eq!(website.status, "suspended");
    let suspended_config = WebsiteWebServerConfig::query()
        .filter(WebsiteWebServerConfig::website_id.eq(website.id) & WebsiteWebServerConfig::engine.eq("nginx"))
        .first_or_fail()
        .await?;
    assert!(suspended_config.config.contains("return 503;"));
    assert!(!suspended_config.config.contains("try_files"));
    assert!(!suspended_config.config.contains("fastcgi_pass"));
    let jobs = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id) & NodeJob::kind.eq("nginx.apply_site"))
        .order_by(NodeJob::id.desc())
        .get()
        .await?;
    let payload: serde_json::Value = serde_json::from_str(jobs[0].payload.as_deref().unwrap()).unwrap();
    assert!(payload["config"].as_str().unwrap().contains("return 503;"));

    app.post(format!("/reseller/tenants/{}/activate", tenant.id))
        .acting_as(&reseller)
        .await
        .assert_redirect_to("/reseller");

    let website = Website::query()
        .filter(Website::id.eq(website.id))
        .first_or_fail()
        .await?;
    assert_ne!(website.status, "suspended");
    let restored_config = WebsiteWebServerConfig::query()
        .filter(WebsiteWebServerConfig::website_id.eq(website.id) & WebsiteWebServerConfig::engine.eq("nginx"))
        .first_or_fail()
        .await?;
    assert!(restored_config.config.contains("try_files $uri $uri/ /index.php?$query_string;"));
    assert!(!restored_config.config.contains("return 503;"));
    let jobs = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id) & NodeJob::kind.eq("nginx.apply_site"))
        .order_by(NodeJob::id.desc())
        .get()
        .await?;
    let payload: serde_json::Value = serde_json::from_str(jobs[0].payload.as_deref().unwrap()).unwrap();
    assert!(!payload["config"].as_str().unwrap().contains("return 503;"));

    Ok(())
}
