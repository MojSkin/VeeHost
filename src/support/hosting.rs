use laravel::model::{create, update};
use laravel::str;
use serde_json::json;

use crate::models::{Domain, NodeJob, RuntimeProfile, Tenant, User, Website, WebsiteRelease, WebsiteWebServerConfig};
use crate::support::web_server;

/// Return the user's personal tenant, creating it on first use.
pub async fn personal_tenant(user: &User) -> laravel::Result<Tenant> {
    let slug = format!("user-{}", user.id);

    let tenant = match Tenant::query().filter(Tenant::slug.eq(&slug)).first().await? {
        Some(tenant) => tenant,
        None => {
            create!(Tenant {
        parent_id: None,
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

/// Default runtime profiles. Every environment needs these rows before a website can be created.
pub const RUNTIME_PROFILES: &[(&str, &str, Option<&str>, &str)] = &[
    ("No runtime", "none", None, "static"),
    ("PHP-FPM 8.1", "php-fpm", Some("8.1"), "php,laravel"),
    ("PHP-FPM 8.2", "php-fpm", Some("8.2"), "php,laravel"),
    ("PHP-FPM 8.3", "php-fpm", Some("8.3"), "php,laravel"),
    ("Node.js 22", "node", Some("22"), "process-app"),
    ("Docker 27", "docker", Some("27"), "docker-app"),
];

/// Create any missing default runtime profiles. Safe to call on every request.
pub async fn ensure_runtime_profiles() -> laravel::Result<()> {
    for (name, kind, version, capabilities) in RUNTIME_PROFILES {
        let existing = match version {
            Some(version) => {
                RuntimeProfile::query()
                    .filter(RuntimeProfile::kind.eq(*kind) & RuntimeProfile::version.eq(*version))
                    .first()
                    .await?
            }
            None => {
                RuntimeProfile::query()
                    .filter(RuntimeProfile::kind.eq(*kind))
                    .first()
                    .await?
            }
        };

        if existing.is_none() {
            create!(RuntimeProfile {
                name: *name,
                kind: *kind,
                version: *version,
                status: "active",
                supported: true,
                capabilities: Some((*capabilities).to_owned()),
            })
            .await?;
        }
    }

    Ok(())
}

/// Pick the runtime profile that matches a website type and optional PHP version.
/// Only a missing profile for the requested kind is created as a fallback; the full set of
/// default profiles is expected to be seeded at deployment time.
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

    if let Some(profile) = query.order_by(RuntimeProfile::id.asc()).first().await? {
        return Ok(Some(profile));
    }

    // Fallback: reuse an existing (possibly inactive) profile of the same kind/version.
    let mut fallback_query = RuntimeProfile::query().filter(RuntimeProfile::kind.eq(kind));
    if kind == "php-fpm"
        && let Some(version) = php_version
    {
        fallback_query = fallback_query.filter(RuntimeProfile::version.eq(version));
    }
    if let Some(profile) = fallback_query.order_by(RuntimeProfile::id.asc()).first().await? {
        return Ok(Some(profile));
    }

    if kind == "php-fpm" {
        let version = php_version.unwrap_or("8.3");
        let profile = create!(RuntimeProfile {
            name: format!("PHP-FPM {version}"),
            kind: "php-fpm",
            version: Some(version.to_owned()),
            status: "active",
            supported: true,
            capabilities: Some("php,laravel".to_owned()),
        })
        .await?;

        return Ok(Some(profile));
    }

    if kind == "none" {
        let profile = create!(RuntimeProfile {
            name: "No runtime",
            kind: "none",
            version: None::<String>,
            status: "active",
            supported: true,
            capabilities: Some("static".to_owned()),
        })
        .await?;

        return Ok(Some(profile));
    }

    if let Some(default) = RUNTIME_PROFILES.iter().find(|(_, k, _, _)| *k == kind) {
        let (name, _, version, capabilities) = default;
        let profile = create!(RuntimeProfile {
            name: *name,
            kind,
            version: *version,
            status: "active",
            supported: true,
            capabilities: Some((*capabilities).to_owned()),
        })
        .await?;

        return Ok(Some(profile));
    }

    Ok(None)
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

    let active_release = WebsiteRelease::query()
        .filter(WebsiteRelease::website_id.eq(website.id) & WebsiteRelease::status.eq("active"))
        .order_by(WebsiteRelease::id.desc())
        .first()
        .await?;

    let (nginx, php_fpm) = match active_release.as_ref().map(|release| release.path.as_str()) {
        Some(release_path) => (
            web_server::render_nginx_for_release(website, &domains, release_path),
            web_server::render_php_fpm_for_release(website, release_path),
        ),
        None => (
            web_server::render_nginx(website, &domains),
            web_server::render_php_fpm(website),
        ),
    };
    let nginx_row = store_config(website, "nginx", &nginx).await?;
    let nginx_checksum = nginx_row.checksum.clone();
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

        if website.status != "suspended" {
            update!(website { status: "provisioning" }).await?;
        }
    } else if website.status != "suspended" {
        update!(website { status: "pending" }).await?;
    }

    Ok(())
}

/// Apply a tenant status change to all of its websites and queue the new configs.
pub async fn sync_tenant_suspension(tenant_id: u64, suspended: bool) -> laravel::Result<()> {
    let websites = Website::query()
        .filter(Website::tenant_id.eq(tenant_id))
        .order_by(Website::id.asc())
        .get()
        .await?;

    for mut website in websites {
        if suspended {
            if website.status == "suspended" {
                continue;
            }
            update!(website { status: "suspended" }).await?;
            sync_web_server(&mut website).await?;
        } else if website.status == "suspended" {
            update!(website { status: "active" }).await?;
            sync_web_server(&mut website).await?;
        }
    }

    Ok(())
}
