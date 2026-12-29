use laravel::model::{create, update};
use laravel::str;
use serde_json::json;

use crate::models::{Domain, NodeJob, RuntimeProfile, Tenant, User, Website, WebsiteWebServerConfig};
use crate::support::web_server;

/// Return the user's personal tenant, creating it on first use.
pub async fn personal_tenant(user: &User) -> laravel::Result<Tenant> {
    let slug = format!("user-{}", user.id);

    let tenant = match Tenant::query().filter(Tenant::slug.eq(&slug)).first().await? {
        Some(tenant) => tenant,
        None => {
            create!(Tenant {
                name: format!("{}'s workspace", user.name),
                slug: &slug,
                owner_id: Some(user.id),
                status: "active",
            })
            .await?
        }
    };

    tenant.users().attach_missing([user.id]).await?;

    Ok(tenant)
}

/// Pick the runtime profile that matches a website type and optional PHP version.
pub async fn runtime_for(website_type: &str, php_version: Option<&str>) -> laravel::Result<Option<RuntimeProfile>> {
    let Some(kind) = web_server::runtime_kind_for(website_type) else {
        return Ok(None);
    };

    let mut query = RuntimeProfile::query().filter(RuntimeProfile::kind.eq(kind) & RuntimeProfile::status.eq("active"));

    if kind == "php-fpm"
        && let Some(version) = php_version
    {
        query = query.filter(RuntimeProfile::version.eq(version));
    }

    query.order_by(RuntimeProfile::id.asc()).first().await
}

fn next_version(current: Option<&WebsiteWebServerConfig>) -> u32 {
    current.map(|config| config.version + 1).unwrap_or(1)
}

async fn store_config(website: &Website, engine: &str, config: &str) -> laravel::Result<WebsiteWebServerConfig> {
    let existing = WebsiteWebServerConfig::query()
        .filter(WebsiteWebServerConfig::website_id.eq(website.id) & WebsiteWebServerConfig::engine.eq(engine))
        .order_by(WebsiteWebServerConfig::version.desc())
        .first()
        .await?;

    let version = next_version(existing.as_ref());
    let checksum = web_server::checksum(config);

    match existing {
        Some(mut row) => {
            update!(row {
                version,
                status: "pending",
                config,
                checksum: Some(checksum),
                applied_at: None::<laravel::time::Timestamp>,
            })
            .await?;

            Ok(row)
        }
        None => {
            create!(WebsiteWebServerConfig {
                website_id: website.id,
                engine,
                version,
                status: "pending",
                config,
                checksum: Some(checksum),
                applied_at: None,
            })
            .await
        }
    }
}

pub async fn queue_job(website: &Website, kind: &str, payload: serde_json::Value) -> laravel::Result<()> {
    let Some(node_id) = website.node_id else {
        return Ok(());
    };

    create!(NodeJob {
        node_id,
        kind,
        payload: Some(payload.to_string()),
        output: None,
        error: None,
        idempotency_key: Some(format!("site-{}-{}-{}", website.id, kind, str::random(12))),
        signature: None,
        status: "pending",
        max_attempts: 3,
        available_at: None,
        completed_at: None,
        ..
    })
    .await?;

    Ok(())
}

/// Regenerate the web server configs for a website and queue node jobs when it has a node.
pub async fn sync_web_server(website: &mut Website) -> laravel::Result<()> {
    let domains = Domain::query()
        .filter(Domain::website_id.eq(website.id))
        .order_by(Domain::id.asc())
        .get()
        .await?;

    let nginx = web_server::render_nginx(website, &domains);
    let nginx_row = store_config(website, "nginx", &nginx).await?;
    let nginx_checksum = nginx_row.checksum.clone();

    let php_fpm = web_server::render_php_fpm(website);
    let php_row = match php_fpm.as_deref() {
        Some(config) => Some(store_config(website, "php-fpm", config).await?),
        None => None,
    };

    if website.node_id.is_some() {
        queue_job(
            website,
            "nginx.apply_site",
            json!({
                "website_id": website.id,
                "slug": website.slug,
                "path": web_server::nginx_config_path(website),
                "config": nginx,
                "checksum": nginx_checksum,
            }),
        )
        .await?;

        if let Some(row) = &php_row {
            queue_job(
                website,
                "php_fpm.apply_pool",
                json!({
                    "website_id": website.id,
                    "slug": website.slug,
                    "path": web_server::php_fpm_pool_path(website),
                    "config": row.config,
                    "checksum": row.checksum,
                }),
            )
            .await?;
        }

        update!(website { status: "provisioning" }).await?;
    } else {
        update!(website { status: "pending" }).await?;
    }

    Ok(())
}
