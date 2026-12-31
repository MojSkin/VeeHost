use app::models::{
    Tenant, Website, WebsiteDeployment, WebsiteEnvironment, WebsiteEnvironmentVariable, WebsiteHealthCheck, WebsiteLog,
    WebsiteRelease, WebsiteRuntimeSetting,
};
use app::support::web_server;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn website_data_model_covers_all_guide_tables(app: Application) -> laravel::Result<()> {
    let _ = &app;

    let tenant = create!(Tenant {
        parent_id: None,
        name: "Acme Hosting",
        slug: "acme-hosting",
        owner_id: None,
        status: "active",
    })
    .await?;

    let site = create!(Website {
        tenant_id: tenant.id,
        name: "Storefront",
        slug: "storefront",
        website_type: "static",
        document_root: "public",
        status: "pending",
    })
    .await?;

    create!(WebsiteEnvironment {
        website_id: site.id,
        name: "production",
        branch: Some("main".to_owned()),
        document_root: Some("public".to_owned()),
        status: "active",
    })
    .await?;

    create!(WebsiteRuntimeSetting {
        website_id: site.id,
        key: "queue.workers",
        value: Some("2".to_owned()),
        is_secret: false,
    })
    .await?;

    create!(WebsiteEnvironmentVariable {
        website_id: site.id,
        key: "APP_ENV",
        value: Some("production".to_owned()),
        is_secret: false,
    })
    .await?;

    let release = create!(WebsiteRelease {
        website_id: site.id,
        version: "1",
        path: format!("/home/veehost/tenants/{}/sites/{}/releases/1", tenant.id, site.id),
        commit_hash: Some("abc123".to_owned()),
        status: "active",
        deployed_at: Some(laravel::now()),
    })
    .await?;

    create!(WebsiteDeployment {
        website_id: site.id,
        release_id: Some(release.id),
        method: "zip",
        status: "completed",
        source: Some("upload.zip".to_owned()),
        log: None,
        started_at: Some(laravel::now()),
        finished_at: Some(laravel::now()),
    })
    .await?;

    create!(WebsiteHealthCheck {
        website_id: site.id,
        url: "https://storefront.example.com".to_owned(),
        status_code: Some(200),
        ok: true,
        response_ms: Some(42),
        message: None,
        checked_at: laravel::now(),
    })
    .await?;

    create!(WebsiteLog {
        website_id: site.id,
        level: "info",
        source: Some("provision".to_owned()),
        message: "Site created".to_owned(),
        created_at: Some(laravel::now()),
    })
    .await?;

    assert_eq!(
        WebsiteEnvironment::query()
            .filter(WebsiteEnvironment::website_id.eq(site.id))
            .count()
            .await?,
        1
    );
    assert_eq!(
        WebsiteRuntimeSetting::query()
            .filter(WebsiteRuntimeSetting::website_id.eq(site.id))
            .count()
            .await?,
        1
    );
    assert_eq!(
        WebsiteEnvironmentVariable::query()
            .filter(WebsiteEnvironmentVariable::website_id.eq(site.id))
            .count()
            .await?,
        1
    );
    assert_eq!(
        WebsiteRelease::query()
            .filter(WebsiteRelease::website_id.eq(site.id))
            .count()
            .await?,
        1
    );
    assert_eq!(
        WebsiteDeployment::query()
            .filter(WebsiteDeployment::website_id.eq(site.id))
            .count()
            .await?,
        1
    );
    assert_eq!(
        WebsiteHealthCheck::query()
            .filter(WebsiteHealthCheck::website_id.eq(site.id))
            .count()
            .await?,
        1
    );
    assert_eq!(
        WebsiteLog::query()
            .filter(WebsiteLog::website_id.eq(site.id))
            .count()
            .await?,
        1
    );

    assert_eq!(site.domains().count().await?, 0);
    assert_eq!(site.environments().count().await?, 1);
    assert_eq!(site.releases().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn site_root_uses_the_standard_tenant_site_layout(app: Application) -> laravel::Result<()> {
    let _ = &app;

    let tenant = create!(Tenant {
        parent_id: None,
        name: "Path Tenant",
        slug: "path-tenant",
        owner_id: None,
        status: "active",
    })
    .await?;

    let site = create!(Website {
        tenant_id: tenant.id,
        name: "Path Site",
        slug: "path-site",
        website_type: "static",
        document_root: "public",
        status: "pending",
    })
    .await?;

    let expected = format!("/home/veehost/tenants/{}/sites/{}/current/public", tenant.id, site.id);
    assert_eq!(web_server::site_root(&site), expected);
    assert_eq!(
        web_server::site_base_path(&site),
        format!("/home/veehost/tenants/{}/sites/{}", tenant.id, site.id)
    );
    assert!(web_server::render_nginx(&site, &[]).contains(&format!("root {expected};")));

    Ok(())
}
