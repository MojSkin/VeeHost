use app::models::{Domain, Node, NodeJob, Role, RuntimeProfile, Tenant, User, Website, WebsiteWebServerConfig};
use app::support::permissions as catalog;
use app::support::web_server;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn grant_role(user: &User, role_name: &str) -> laravel::Result<()> {
    let role = Role::query().filter(Role::name.eq(role_name)).first_or_fail().await?;
    user.roles().attach(role.id).await?;
    Ok(())
}

async fn customer() -> laravel::Result<User> {
    let user = User::factory().create().await?;
    grant_role(&user, catalog::CUSTOMER_ROLE).await?;
    Ok(user)
}

async fn node() -> laravel::Result<Node> {
    create!(Node {
        name: "node-1",
        hostname: Some("node1.example.com".to_owned()),
        ip_address: Some("203.0.113.10".to_owned()),
        status: "online",
        last_seen_at: Some(laravel::now()),
    })
    .await
}

#[laravel::test]
async fn web_server_config_generation_respects_website_type(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let tenant = create!(Tenant {
        parent_id: None,
        name: "Acme",
        slug: "acme",
        owner_id: None,
        status: "active",
    })
    .await?;

    let static_site = create!(Website {
        tenant_id: tenant.id,
        name: "Static",
        slug: "static-site",
        primary_domain: Some("static.example.com".to_owned()),
        website_type: "static",
        document_root: "public",
        status: "pending",
    })
    .await?;

    let nginx = web_server::render_nginx(&static_site, &[]);
    assert!(nginx.contains("server_name static.example.com;"));
    assert!(nginx.contains("try_files $uri $uri/ =404;"));
    assert!(!nginx.contains("listen 443 ssl;"));
    assert!(web_server::render_php_fpm(&static_site).is_none());

    let secure_domain = create!(Domain {
        website_id: static_site.id,
        tenant_id: tenant.id,
        name: "static.example.com",
        kind: "primary",
        status: "active",
        ssl_enabled: true,
    })
    .await?;

    let secure_nginx = web_server::render_nginx(&static_site, &[secure_domain]);
    assert!(secure_nginx.contains("listen 80;"));
    assert!(secure_nginx.contains("listen 443 ssl;"));
    assert!(secure_nginx.contains("ssl_certificate /etc/letsencrypt/live/static.example.com/fullchain.pem;"));
    assert!(secure_nginx.contains("ssl_certificate_key /etc/letsencrypt/live/static.example.com/privkey.pem;"));
    assert!(secure_nginx.contains("try_files $uri $uri/ =404;"));

    let php_site = create!(Website {
        tenant_id: tenant.id,
        name: "PHP",
        slug: "php-site",
        primary_domain: Some("php.example.com".to_owned()),
        website_type: "php",
        document_root: "public",
        status: "pending",
        php_version: Some("8.2".to_owned()),
    })
    .await?;

    let php_nginx = web_server::render_nginx(&php_site, &[]);
    assert!(php_nginx.contains("php8.2-fpm-php-site.sock"));
    assert!(php_nginx.contains("location ~ \\.php$"));

    let pool = web_server::render_php_fpm(&php_site).expect("php pool");
    assert!(pool.contains("[veehost-php-site]"));
    assert!(pool.contains("user = veehost_"));
    assert!(pool.contains("php8.2-fpm-php-site.sock"));

    Ok(())
}

#[laravel::test]
async fn validation_rules_block_unsafe_values(app: Application) {
    let _ = &app;

    assert!(web_server::valid_document_root("public"));
    assert!(web_server::valid_document_root("public/build"));
    assert!(web_server::valid_document_root("."));
    assert!(!web_server::valid_document_root(".."));
    assert!(!web_server::valid_document_root("../etc"));
    assert!(!web_server::valid_document_root("/etc/passwd"));
    assert!(!web_server::valid_document_root(".env"));

    assert!(web_server::valid_domain("example.com"));
    assert!(web_server::valid_domain("sub.example.co.uk"));
    assert!(!web_server::valid_domain("example"));
    assert!(!web_server::valid_domain("-bad.example.com"));
    assert!(!web_server::valid_domain("bad domain.com"));
}

#[laravel::test]
async fn customers_can_create_static_websites_without_php_runtime(app: Application) -> laravel::Result<()> {
    let user = customer().await?;

    app.post("/websites")
        .acting_as(&user)
        .form([
            ("name", "My Static Site"),
            ("website_type", "static"),
            ("document_root", "public"),
        ])
        .await
        .assert_redirect_to("/websites");

    let site = Website::query()
        .filter(Website::slug.eq("my-static-site"))
        .first_or_fail()
        .await?;

    assert_eq!(site.website_type, "static");
    assert_eq!(site.owner_id, Some(user.id));

    let runtime = RuntimeProfile::query()
        .filter(RuntimeProfile::id.eq(site.runtime_profile_id.unwrap()))
        .first_or_fail()
        .await?;
    assert_eq!(runtime.kind, "none");

    let nginx = WebsiteWebServerConfig::query()
        .filter(WebsiteWebServerConfig::website_id.eq(site.id))
        .first_or_fail()
        .await?;
    assert_eq!(nginx.engine, "nginx");
    assert!(nginx.config.contains("try_files $uri $uri/ =404;"));

    let php_configs = WebsiteWebServerConfig::query()
        .filter(WebsiteWebServerConfig::website_id.eq(site.id) & WebsiteWebServerConfig::engine.eq("php-fpm"))
        .count()
        .await?;
    assert_eq!(php_configs, 0);

    Ok(())
}

#[laravel::test]
async fn php_websites_get_a_php_fpm_pool_and_queue_node_jobs(app: Application) -> laravel::Result<()> {
    let user = customer().await?;
    let node = node().await?;

    app.post("/websites")
        .acting_as(&user)
        .form([
            ("name", "Blog"),
            ("website_type", "laravel"),
            ("document_root", "public"),
            ("php_version", "8.3"),
            ("node_id", &node.id.to_string()),
        ])
        .await
        .assert_redirect_to("/websites");

    let site = Website::query()
        .filter(Website::slug.eq("blog"))
        .first_or_fail()
        .await?;

    assert_eq!(site.website_type, "laravel");
    assert_eq!(site.status, "provisioning");

    let configs = WebsiteWebServerConfig::query()
        .filter(WebsiteWebServerConfig::website_id.eq(site.id))
        .get()
        .await?;
    assert_eq!(configs.len(), 2);
    assert!(configs.iter().any(|config| config.engine == "nginx"));
    assert!(configs.iter().any(|config| config.engine == "php-fpm"));

    let jobs = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id))
        .order_by(NodeJob::id.asc())
        .get()
        .await?;
    assert_eq!(jobs.len(), 2);
    assert!(jobs.iter().any(|job| job.kind == "nginx.apply_site"));
    assert!(jobs.iter().any(|job| job.kind == "php_fpm.apply_pool"));
    assert!(jobs.iter().all(|job| job.status == "pending"));

    Ok(())
}

#[laravel::test]
async fn domains_can_be_added_and_removed_for_a_website(app: Application) -> laravel::Result<()> {
    let user = customer().await?;

    app.post("/websites")
        .acting_as(&user)
        .form([
            ("name", "Shop"),
            ("website_type", "static"),
            ("document_root", "public"),
        ])
        .await
        .assert_redirect_to("/websites");

    let site = Website::query()
        .filter(Website::slug.eq("shop"))
        .first_or_fail()
        .await?;

    app.post(format!("/websites/{}/domains", site.id))
        .acting_as(&user)
        .form([("name", "Shop.Example.com"), ("kind", "primary")])
        .await
        .assert_redirect_to("/websites");

    let domain = Domain::query()
        .filter(Domain::name.eq("shop.example.com"))
        .first_or_fail()
        .await?;
    assert_eq!(domain.website_id, site.id);
    assert_eq!(domain.tenant_id, site.tenant_id);

    let site = Website::query().filter(Website::id.eq(site.id)).first_or_fail().await?;
    assert_eq!(site.primary_domain.as_deref(), Some("shop.example.com"));

    let nginx = WebsiteWebServerConfig::query()
        .filter(WebsiteWebServerConfig::website_id.eq(site.id))
        .order_by(WebsiteWebServerConfig::version.desc())
        .first_or_fail()
        .await?;
    assert!(nginx.config.contains("server_name shop.example.com;"));

    app.post(format!("/domains/{}/delete", domain.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/websites");

    assert_eq!(Domain::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn customers_cannot_manage_another_users_website(app: Application) -> laravel::Result<()> {
    let owner = customer().await?;
    let stranger = customer().await?;

    app.post("/websites")
        .acting_as(&owner)
        .form([
            ("name", "Private"),
            ("website_type", "static"),
            ("document_root", "public"),
        ])
        .await
        .assert_redirect_to("/websites");

    let site = Website::query()
        .filter(Website::slug.eq("private"))
        .first_or_fail()
        .await?;

    app.get("/websites")
        .acting_as(&stranger)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Websites/Index")
        .has_count("websites", 0);

    app.post(format!("/websites/{}/delete", site.id))
        .acting_as(&stranger)
        .await
        .assert_forbidden();

    app.post(format!("/websites/{}/domains", site.id))
        .acting_as(&stranger)
        .form([("name", "hijack.example.com")])
        .await
        .assert_forbidden();

    assert!(
        Website::query()
            .filter(Website::id.eq(site.id))
            .first()
            .await?
            .is_some()
    );

    Ok(())
}

#[laravel::test]
async fn unsafe_document_roots_and_domains_are_rejected(app: Application) -> laravel::Result<()> {
    let user = customer().await?;

    app.post("/websites")
        .acting_as(&user)
        .from("/websites")
        .form([
            ("name", "Unsafe"),
            ("website_type", "static"),
            ("document_root", "../etc"),
        ])
        .await
        .assert_redirect_back_with_errors(&["document_root"]);

    app.post("/websites")
        .acting_as(&user)
        .form([
            ("name", "Safe"),
            ("website_type", "static"),
            ("document_root", "public"),
        ])
        .await
        .assert_redirect_to("/websites");

    let site = Website::query()
        .filter(Website::slug.eq("safe"))
        .first_or_fail()
        .await?;

    app.post(format!("/websites/{}/domains", site.id))
        .acting_as(&user)
        .from("/websites")
        .form([("name", "not a domain")])
        .await
        .assert_redirect_back_with_errors(&["name"]);

    Ok(())
}

#[laravel::test]
async fn wordpress_websites_use_php_fpm_and_wordpress_nginx_rules(app: Application) -> laravel::Result<()> {
    let user = customer().await?;

    app.post("/websites")
        .acting_as(&user)
        .form([
            ("name", "My Blog"),
            ("website_type", "wordpress"),
            ("document_root", "."),
            ("php_version", "8.3"),
        ])
        .await
        .assert_redirect_to("/websites");

    let site = Website::query()
        .filter(Website::slug.eq("my-blog"))
        .first_or_fail()
        .await?;

    assert_eq!(site.website_type, "wordpress");
    assert_eq!(site.document_root, ".");

    let runtime = RuntimeProfile::query()
        .filter(RuntimeProfile::id.eq(site.runtime_profile_id.unwrap()))
        .first_or_fail()
        .await?;
    assert_eq!(runtime.kind, "php-fpm");

    let nginx = WebsiteWebServerConfig::query()
        .filter(WebsiteWebServerConfig::website_id.eq(site.id) & WebsiteWebServerConfig::engine.eq("nginx"))
        .first_or_fail()
        .await?;
    assert!(nginx.config.contains("try_files $uri $uri/ /index.php?$args;"));
    assert!(nginx.config.contains("location = /wp-config.php"));
    assert!(nginx.config.contains("deny all;"));

    let pool = WebsiteWebServerConfig::query()
        .filter(WebsiteWebServerConfig::website_id.eq(site.id) & WebsiteWebServerConfig::engine.eq("php-fpm"))
        .first_or_fail()
        .await?;
    assert_eq!(pool.engine, "php-fpm");

    Ok(())
}

#[laravel::test]
async fn project_root_document_roots_and_missing_runtime_profiles_work(app: Application) -> laravel::Result<()> {
    let user = customer().await?;

    for profile in RuntimeProfile::query().get().await? {
        profile.delete().await?;
    }
    assert_eq!(RuntimeProfile::query().count().await?, 0);

    app.post("/websites")
        .acting_as(&user)
        .form([
            ("name", "Static Root"),
            ("website_type", "static"),
            ("document_root", "."),
        ])
        .await
        .assert_redirect_to("/websites");

    let static_site = Website::query()
        .filter(Website::slug.eq("static-root"))
        .first_or_fail()
        .await?;
    assert_eq!(static_site.document_root, ".");

    let static_runtime = RuntimeProfile::query()
        .filter(RuntimeProfile::id.eq(static_site.runtime_profile_id.unwrap()))
        .first_or_fail()
        .await?;
    assert_eq!(static_runtime.kind, "none");

    let base = format!(
        "/home/veehost/tenants/{}/sites/{}/current",
        static_site.tenant_id, static_site.id
    );
    assert_eq!(web_server::site_root(&static_site), base);
    let nginx = WebsiteWebServerConfig::query()
        .filter(WebsiteWebServerConfig::website_id.eq(static_site.id))
        .order_by(WebsiteWebServerConfig::version.desc())
        .first_or_fail()
        .await?;
    assert!(nginx.config.contains(&format!("root {base};")));
    assert!(!nginx.config.contains("/current/."));

    app.post("/websites")
        .acting_as(&user)
        .form([
            ("name", "WordPress Root"),
            ("website_type", "php"),
            ("php_version", "8.4"),
            ("document_root", "."),
        ])
        .await
        .assert_redirect_to("/websites");

    let php_site = Website::query()
        .filter(Website::slug.eq("wordpress-root"))
        .first_or_fail()
        .await?;
    assert_eq!(php_site.document_root, ".");
    assert_eq!(php_site.php_version.as_deref(), Some("8.4"));

    let php_runtime = RuntimeProfile::query()
        .filter(RuntimeProfile::id.eq(php_site.runtime_profile_id.unwrap()))
        .first_or_fail()
        .await?;
    assert_eq!(php_runtime.kind, "php-fpm");
    assert_eq!(php_runtime.version.as_deref(), Some("8.4"));

    let php_base = format!(
        "/home/veehost/tenants/{}/sites/{}/current",
        php_site.tenant_id, php_site.id
    );
    let pool = web_server::render_php_fpm(&php_site).expect("php pool");
    assert!(pool.contains(&format!("chdir = {php_base}")));

    Ok(())
}
