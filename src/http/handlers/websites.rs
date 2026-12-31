use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::json;

use crate::models::{Domain, Node, RuntimeProfile, SslCertificate, Tenant, User, Website, WebsitePolicy};
use crate::support::{access, audit, hosting, permissions, quotas, scheduler, web_server};

#[derive(Serialize)]
pub struct DomainRow {
    pub id: u64,
    pub name: String,
    pub kind: String,
    pub status: String,
    pub ssl_enabled: bool,
    pub ssl_certificate_id: Option<u64>,
    pub ssl_status: Option<String>,
    pub ssl_expires_at: Option<Timestamp>,
}

#[derive(Serialize)]
pub struct QuotaRow {
    pub max_databases: i64,
    pub max_processes: i64,
    pub max_cron_jobs: i64,
    pub databases: i64,
    pub processes: i64,
    pub cron_jobs: i64,
}

#[derive(Serialize)]
pub struct TenantOptionRow {
    pub id: u64,
    pub name: String,
    pub slug: String,
}

#[derive(Serialize)]
pub struct WebsiteRow {
    pub id: u64,
    pub name: String,
    pub slug: String,
    pub primary_domain: Option<String>,
    pub website_type: String,
    pub runtime: Option<String>,
    pub document_root: String,
    pub status: String,
    pub php_version: Option<String>,
    pub upstream_port: Option<i32>,
    pub node_id: Option<u64>,
    pub domains: Vec<DomainRow>,
    pub quota: QuotaRow,
}

fn runtime_label(profile: &RuntimeProfile) -> String {
    match profile.version.as_deref() {
        Some(version) => format!("{} {}", profile.name, version),
        None => profile.name.clone(),
    }
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    access::authorize(&user, permissions::WEBSITES_VIEW).await?;

    let websites = Website::query().order_by(Website::id.desc()).get().await?;
    let runtime_profiles = RuntimeProfile::query()
        .filter(RuntimeProfile::status.eq("active"))
        .order_by(RuntimeProfile::id.asc())
        .get()
        .await?;

    let mut rows = Vec::new();
    for website in websites {
        if !access::can_access_tenant(&user, website.tenant_id).await? {
            continue;
        }

        let domains = Domain::query()
            .filter(Domain::website_id.eq(website.id))
            .order_by(Domain::id.asc())
            .get()
            .await?;

        let runtime = match website.runtime_profile_id {
            Some(id) => RuntimeProfile::query()
                .filter(RuntimeProfile::id.eq(id))
                .first()
                .await?
                .map(|profile| runtime_label(&profile)),
            None => None,
        };

        let mut domain_rows = Vec::with_capacity(domains.len());
        for domain in domains {
            let certificate = SslCertificate::query()
                .filter(SslCertificate::domain_id.eq(domain.id))
                .order_by(SslCertificate::id.desc())
                .first()
                .await?;

            domain_rows.push(DomainRow {
                id: domain.id,
                name: domain.name,
                kind: domain.kind,
                status: domain.status,
                ssl_enabled: domain.ssl_enabled,
                ssl_certificate_id: certificate.as_ref().map(|row| row.id),
                ssl_status: certificate.as_ref().map(|row| row.status.clone()),
                ssl_expires_at: certificate.as_ref().and_then(|row| row.expires_at),
            });
        }

        let limits = quotas::limits(website.id).await?;
        let usage = quotas::usage(website.id).await?;

        rows.push(WebsiteRow {
            id: website.id,
            name: website.name.clone(),
            slug: website.slug.clone(),
            primary_domain: website.primary_domain.clone(),
            website_type: website.website_type.clone(),
            runtime,
            document_root: website.document_root.clone(),
            status: website.status.clone(),
            php_version: website.php_version.clone(),
            upstream_port: website.upstream_port,
            node_id: website.node_id,
            domains: domain_rows,
            quota: QuotaRow {
                max_databases: limits.max_databases,
                max_processes: limits.max_processes,
                max_cron_jobs: limits.max_cron_jobs,
                databases: usage.databases,
                processes: usage.processes,
                cron_jobs: usage.cron_jobs,
            },
        });
    }

    let all_tenants = Tenant::query().order_by(Tenant::id.asc()).get().await?;
    let mut tenant_options = Vec::new();
    for tenant in all_tenants {
        if tenant.status != "active" {
            continue;
        }
        if access::can_access_tenant(&user, tenant.id).await? {
            tenant_options.push(TenantOptionRow {
                id: tenant.id,
                name: tenant.name,
                slug: tenant.slug,
            });
        }
    }

    let nodes = Node::query().order_by(Node::name.asc()).get().await?;
    let node_options: Vec<serde_json::Value> = nodes
        .iter()
        .map(|node| json!({ "id": node.id, "name": node.name, "status": node.status }))
        .collect();

    Ok(inertia::render(
        "Websites/Index",
        props! {
            websites => rows,
            websiteTypes => web_server::SITE_TYPES,
            runtimeProfiles => runtime_profiles,
            tenants => tenant_options,
            nodes => node_options,
            canManage => access::has_permission(&user, permissions::WEBSITES_MANAGE).await?,
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct SaveWebsite {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required, one_of(["static", "php", "laravel", "wordpress", "static-build", "process-app", "docker-app"]))]
    website_type: String,
    #[validate(required, max_length(255))]
    document_root: String,
    #[validate(max_length(20))]
    php_version: Option<String>,
    #[validate(max_length(100))]
    slug: Option<String>,
    upstream_port: Option<i32>,
    node_id: Option<u64>,
    #[serde(default)]
    tenant_id: Option<u64>,
}

fn normalized_php_version(form: &SaveWebsite) -> Option<String> {
    if !matches!(form.website_type.as_str(), "php" | "laravel" | "wordpress") {
        return None;
    }

    let version = form
        .php_version
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("8.3");

    Some(version.to_owned())
}

fn valid_php_version(version: &str) -> bool {
    !version.is_empty()
        && version.len() <= 20
        && version
            .chars()
            .all(|character| character.is_ascii_digit() || character == '.')
}

async fn validate_node(node_id: Option<u64>) -> laravel::Result<()> {
    if let Some(node_id) = node_id {
        let exists = Node::query().filter(Node::id.eq(node_id)).first().await?.is_some();
        if !exists {
            invalid!(node_id => "The selected node does not exist.");
        }
    }

    Ok(())
}

async fn validate_slug(slug: &str, ignore_id: Option<u64>) -> laravel::Result<()> {
    if !web_server::valid_slug(slug) {
        invalid!(slug => "The slug may contain lowercase letters, numbers and dashes.");
    }

    let existing = Website::query().filter(Website::slug.eq(slug)).first().await?;
    if existing.is_some_and(|website| Some(website.id) != ignore_id) {
        invalid!(slug => "This slug is already in use.");
    }

    Ok(())
}

pub async fn store(user: Authenticated<User>, Valid(form): Valid<SaveWebsite>) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::WEBSITES_MANAGE).await?;
    if !access::has_permission(&user, permissions::ADMIN_ACCESS).await?
        && access::user_has_suspended_tenant(&user).await?
    {
        return Err(laravel::abort_with(403, "This account is suspended."));
    }

    if !web_server::valid_document_root(&form.document_root) {
        invalid!(document_root => "The document root must be a safe relative path.");
    }

    let slug = form
        .slug
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| web_server::slugify(&form.name));

    validate_slug(&slug, None).await?;

    let php_version = normalized_php_version(&form);
    if let Some(version) = php_version.as_deref()
        && !valid_php_version(version)
    {
        invalid!(php_version => "The PHP version is not valid.");
    }

    let upstream_port = if matches!(form.website_type.as_str(), "process-app" | "docker-app") {
        let Some(port) = form.upstream_port else {
            invalid!(upstream_port => "An upstream port is required for this website type.");
        };
        if !web_server::valid_port(port) {
            invalid!(upstream_port => "The upstream port is not valid.");
        }
        Some(port)
    } else {
        None
    };

    let runtime = hosting::runtime_for(&form.website_type, php_version.as_deref()).await?;
    let Some(runtime) = runtime else {
        invalid!(website_type => "No runtime profile is available for this website type.");
    };

    validate_node(form.node_id).await?;

    // Without an explicit node, schedule the website on the least-loaded online node.
    let node_id = match form.node_id {
        Some(node_id) => Some(node_id),
        None => scheduler::choose_node().await?,
    };

    let tenant = match form.tenant_id {
        Some(tenant_id) => {
            let Some(tenant) = Tenant::query().filter(Tenant::id.eq(tenant_id)).first().await? else {
                invalid!(tenant_id => "The selected tenant does not exist.");
            };
            if !access::can_access_tenant(&user, tenant.id).await? {
                return Err(laravel::abort(403));
            }
            tenant
        }
        None => hosting::personal_tenant(&user).await?,
    };
    if tenant.status != "active" {
        return Err(laravel::abort_with(403, "This tenant is suspended."));
    }

    if quotas::website_limit_reached(tenant.id).await? {
        invalid!(name => "The tenant has reached its website limit.");
    }

    let mut website = create!(Website {
        tenant_id: tenant.id,
        owner_id: tenant.owner_id.or(Some(user.id)),
        node_id,
        runtime_profile_id: Some(runtime.id),
        name: form.name.trim(),
        slug: &slug,
        primary_domain: None,
        website_type: form.website_type.as_str(),
        document_root: form.document_root.trim(),
        status: "pending",
        php_version: php_version.as_deref(),
        upstream_port,
    })
    .await?;

    hosting::sync_web_server(&mut website).await?;

    audit::record(
        Some(&user),
        "websites.created",
        &format!("Created website '{}' ({})", website.name, website.website_type),
    )
    .await?;

    Ok(Redirect::to("/websites").with("status", format!("Website {} was created.", website.name)))
}

pub async fn update(
    user: Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<SaveWebsite>,
) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::WEBSITES_MANAGE).await?;

    let Some(mut website) = Website::query().filter(Website::id.eq(id)).first().await? else {
        return Err(laravel::abort(404));
    };

    if !WebsitePolicy::manage(&user, &website).await? {
        return Err(laravel::abort(403));
    }

    if !web_server::valid_document_root(&form.document_root) {
        invalid!(document_root => "The document root must be a safe relative path.");
    }

    let slug = form
        .slug
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| website.slug.clone());

    validate_slug(&slug, Some(website.id)).await?;

    let php_version = normalized_php_version(&form);
    if let Some(version) = php_version.as_deref()
        && !valid_php_version(version)
    {
        invalid!(php_version => "The PHP version is not valid.");
    }

    let upstream_port = if matches!(form.website_type.as_str(), "process-app" | "docker-app") {
        let Some(port) = form.upstream_port else {
            invalid!(upstream_port => "An upstream port is required for this website type.");
        };
        if !web_server::valid_port(port) {
            invalid!(upstream_port => "The upstream port is not valid.");
        }
        Some(port)
    } else {
        None
    };

    let runtime = hosting::runtime_for(&form.website_type, php_version.as_deref()).await?;
    let Some(runtime) = runtime else {
        invalid!(website_type => "No runtime profile is available for this website type.");
    };

    validate_node(form.node_id).await?;

    update!(website {
        name: form.name.trim(),
        slug: &slug,
        website_type: form.website_type.as_str(),
        document_root: form.document_root.trim(),
        php_version: php_version.as_deref(),
        upstream_port,
        node_id: form.node_id,
        runtime_profile_id: Some(runtime.id),
    })
    .await?;

    hosting::sync_web_server(&mut website).await?;

    audit::record(
        Some(&user),
        "websites.updated",
        &format!("Updated website '{}'", website.name),
    )
    .await?;

    Ok(Redirect::to("/websites").with("status", format!("Website {} was updated.", website.name)))
}

pub async fn destroy(user: Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::WEBSITES_MANAGE).await?;

    let Some(website) = Website::query().filter(Website::id.eq(id)).first().await? else {
        return Err(laravel::abort(404));
    };

    if !WebsitePolicy::manage(&user, &website).await? {
        return Err(laravel::abort(403));
    }

    let name = website.name.clone();
    website.delete().await?;

    audit::record(Some(&user), "websites.deleted", &format!("Deleted website '{name}'")).await?;

    Ok(Redirect::to("/websites").with("status", format!("Website {name} was deleted.")))
}

pub async fn sync(user: Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::WEBSITES_MANAGE).await?;

    let Some(mut website) = Website::query().filter(Website::id.eq(id)).first().await? else {
        return Err(laravel::abort(404));
    };

    if !WebsitePolicy::manage(&user, &website).await? {
        return Err(laravel::abort(403));
    }

    hosting::sync_web_server(&mut website).await?;

    audit::record(
        Some(&user),
        "websites.web_server_synced",
        &format!("Regenerated web server config for '{}'", website.name),
    )
    .await?;

    Ok(Redirect::to("/websites").with(
        "status",
        format!("Web server config for {} was regenerated.", website.name),
    ))
}
