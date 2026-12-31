use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{AdminPolicy, DnsCredential, DnsProvider, DnsSyncLog, DnsZone, User};
use crate::support::{access, audit, dns as dns_support, permissions};

#[laravel::input]
#[validate(authenticated)]
pub struct SaveProvider {
    #[validate(required, max_length(120))]
    name: String,
    #[validate(required, max_length(40))]
    driver: String,
    #[validate(max_length(500))]
    endpoint: Option<String>,
    #[validate(max_length(2048))]
    api_key: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct RotateProviderKey {
    #[validate(required, max_length(2048))]
    api_key: String,
}

#[derive(Serialize)]
pub struct ProviderRow {
    pub id: u64,
    pub name: String,
    pub driver: String,
    pub endpoint: Option<String>,
    pub status: String,
    pub has_api_key: bool,
    pub zones_count: usize,
}

#[derive(Serialize)]
pub struct ProviderWarning {
    pub provider_id: u64,
    pub name: String,
    pub status: String,
    pub message: String,
    pub edit_url: String,
}

#[derive(Serialize)]
pub struct ZoneRow {
    pub id: u64,
    pub name: String,
    pub provider_name: Option<String>,
    pub status: String,
}

#[derive(Serialize)]
pub struct SyncLogRow {
    pub id: u64,
    pub zone_name: Option<String>,
    pub status: String,
    pub message: Option<String>,
    pub synced_at: Option<String>,
    pub created_at: String,
}

async fn authorize_admin(user: &User, permission: &str) -> laravel::Result<()> {
    user.authorize(AdminPolicy::access, ()).await?;
    access::authorize(user, permission).await
}

async fn ensure_unique_name(name: &str, ignore_id: Option<u64>) -> laravel::Result<()> {
    let normalized = name.trim().to_lowercase();
    let providers = DnsProvider::query().get().await?;
    if providers.iter().any(|provider| {
        Some(provider.id) != ignore_id && provider.name.trim().to_lowercase() == normalized
    }) {
        invalid!(name => "A DNS provider with this name already exists.");
    }
    Ok(())
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    authorize_admin(&user, permissions::DNS_VIEW).await?;

    let providers = DnsProvider::query().order_by(DnsProvider::id.asc()).get().await?;
    let zones = DnsZone::query().order_by(DnsZone::id.asc()).get().await?;
    let credentials = DnsCredential::query().get().await?;

    let provider_rows: Vec<ProviderRow> = providers
        .iter()
        .map(|provider| ProviderRow {
            id: provider.id,
            name: provider.name.clone(),
            driver: provider.driver.clone(),
            endpoint: provider.endpoint.clone(),
            status: provider.status.clone(),
            has_api_key: credentials
                .iter()
                .any(|credential| credential.dns_provider_id == provider.id && credential.status == "active"),
            zones_count: zones
                .iter()
                .filter(|zone| zone.dns_provider_id == Some(provider.id))
                .count(),
        })
        .collect();

    let warnings: Vec<ProviderWarning> = providers
        .iter()
        .filter(|provider| provider.status != "active")
        .map(|provider| ProviderWarning {
            provider_id: provider.id,
            name: provider.name.clone(),
            status: provider.status.clone(),
            edit_url: format!("/admin/dns?edit={}", provider.id),
            message: if provider.status == "pending" {
                format!(
                    "DNS provider '{}' is pending and not ready to sync zones.",
                    provider.name
                )
            } else {
                format!(
                    "DNS provider '{}' is inactive; zone sync may fail until it is active again.",
                    provider.name
                )
            },
        })
        .collect();

    let zone_rows: Vec<ZoneRow> = zones
        .iter()
        .map(|zone| ZoneRow {
            id: zone.id,
            name: zone.name.clone(),
            provider_name: zone.dns_provider_id.and_then(|provider_id| {
                providers
                    .iter()
                    .find(|provider| provider.id == provider_id)
                    .map(|provider| provider.name.clone())
            }),
            status: zone.status.clone(),
        })
        .collect();

    let logs = DnsSyncLog::query()
        .order_by(DnsSyncLog::id.desc())
        .limit(50)
        .get()
        .await?;
    let log_rows: Vec<SyncLogRow> = logs
        .into_iter()
        .map(|log| SyncLogRow {
            id: log.id,
            zone_name: zones
                .iter()
                .find(|zone| zone.id == log.dns_zone_id)
                .map(|zone| zone.name.clone()),
            status: log.status,
            message: log.message,
            synced_at: log.synced_at.map(|value| value.to_string()),
            created_at: log.created_at.to_string(),
        })
        .collect();

    Ok(inertia::render(
        "Admin/Dns",
        props! {
            providers => provider_rows,
            warnings => warnings,
            zones => zone_rows,
            syncLogs => log_rows,
            drivers => vec!["powerdns"],
            canManage => access::has_permission(&user, permissions::DNS_MANAGE).await?,
        },
    ))
}

pub async fn store_provider(user: Authenticated<User>, Valid(form): Valid<SaveProvider>) -> laravel::Result<Redirect> {
    authorize_admin(&user, permissions::DNS_MANAGE).await?;

    let name = form.name.trim().to_owned();
    if name.is_empty() {
        invalid!(name => "The provider name is required.");
    }
    ensure_unique_name(&name, None).await?;
    let driver = form.driver.trim().to_ascii_lowercase();
    if !dns_support::valid_provider_driver(&driver) {
        invalid!(driver => "The DNS provider driver is not supported.");
    }
    let endpoint = form
        .endpoint
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    if let Some(ref endpoint) = endpoint
        && !dns_support::valid_endpoint(endpoint)
    {
        invalid!(endpoint => "The endpoint must be an http or https URL.");
    }
    let api_key = form
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);

    let provider = create!(DnsProvider {
        name: name.as_str(),
        driver: driver.as_str(),
        endpoint: endpoint.as_deref(),
        status: "active",
    })
    .await?;

    if let Some(api_key) = api_key {
        let encrypted = laravel::crypt::encrypt_string(&api_key).map_err(|_| laravel::abort(500))?;
        create!(DnsCredential {
            dns_provider_id: provider.id,
            name: Some("API key"),
            secret_encrypted: Some(encrypted.as_str()),
            status: "active",
        })
        .await?;
    }

    audit::record(
        Some(&user),
        "dns.provider_created",
        &format!("Created DNS provider '{}'", provider.name),
    )
    .await?;

    Ok(Redirect::to("/admin/dns").with("status", "DNS provider was created."))
}

async fn store_provider_key(provider_id: u64, api_key: &str) -> laravel::Result<()> {
    let encrypted = laravel::crypt::encrypt_string(api_key).map_err(|_| laravel::abort(500))?;
    let credentials = DnsCredential::query()
        .filter(DnsCredential::dns_provider_id.eq(provider_id) & DnsCredential::status.eq("active"))
        .order_by(DnsCredential::id.asc())
        .get()
        .await?;

    if credentials.is_empty() {
        create!(DnsCredential {
            dns_provider_id: provider_id,
            name: Some("API key"),
            secret_encrypted: Some(encrypted.as_str()),
            status: "active",
        })
        .await?;
        return Ok(());
    }

    for mut credential in credentials {
        update!(credential { secret_encrypted: Some(encrypted.as_str()) }).await?;
    }
    Ok(())
}

pub async fn update_provider(
    user: Authenticated<User>,
    Params(provider_id): Params<u64>,
    Valid(form): Valid<SaveProvider>,
) -> laravel::Result<Redirect> {
    authorize_admin(&user, permissions::DNS_MANAGE).await?;

    let Some(mut provider) = DnsProvider::query()
        .filter(DnsProvider::id.eq(provider_id))
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    let name = form.name.trim().to_owned();
    if name.is_empty() {
        invalid!(name => "The provider name is required.");
    }
    ensure_unique_name(&name, Some(provider.id)).await?;
    let driver = form.driver.trim().to_ascii_lowercase();
    if !dns_support::valid_provider_driver(&driver) {
        invalid!(driver => "The DNS provider driver is not supported.");
    }
    let endpoint = form
        .endpoint
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    if let Some(ref endpoint) = endpoint
        && !dns_support::valid_endpoint(endpoint)
    {
        invalid!(endpoint => "The endpoint must be an http or https URL.");
    }
    let api_key = form
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);

    update!(provider {
        name: name.as_str(),
        driver: driver.as_str(),
        endpoint: endpoint.as_deref(),
    })
    .await?;

    let key_rotated = api_key.is_some();
    if let Some(api_key) = api_key {
        store_provider_key(provider.id, &api_key).await?;
    }

    audit::record(
        Some(&user),
        "dns.provider_updated",
        &format!(
            "Updated DNS provider '{}'{}",
            provider.name,
            if key_rotated { " and rotated its API key" } else { "" }
        ),
    )
    .await?;

    Ok(Redirect::to("/admin/dns").with("status", "DNS provider was updated."))
}

pub async fn rotate_provider_key(
    user: Authenticated<User>,
    Params(provider_id): Params<u64>,
    Valid(form): Valid<RotateProviderKey>,
) -> laravel::Result<Redirect> {
    authorize_admin(&user, permissions::DNS_MANAGE).await?;

    let Some(provider) = DnsProvider::query()
        .filter(DnsProvider::id.eq(provider_id))
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    let api_key = form.api_key.trim();
    if api_key.is_empty() {
        invalid!(api_key => "The API key is required.");
    }

    store_provider_key(provider.id, api_key).await?;

    audit::record(
        Some(&user),
        "dns.provider_key_rotated",
        &format!("Rotated the API key of DNS provider '{}'", provider.name),
    )
    .await?;

    Ok(Redirect::to("/admin/dns").with("status", "DNS provider API key was rotated."))
}

pub async fn destroy_provider(
    user: Authenticated<User>,
    Params(provider_id): Params<u64>,
) -> laravel::Result<Redirect> {
    authorize_admin(&user, permissions::DNS_MANAGE).await?;
    let Some(provider) = DnsProvider::query().filter(DnsProvider::id.eq(provider_id)).first().await? else {
        return Err(laravel::abort(404));
    };

    let credentials = DnsCredential::query()
        .filter(DnsCredential::dns_provider_id.eq(provider.id))
        .get()
        .await?;
    for credential in credentials {
        credential.delete().await?;
    }
    let zones = DnsZone::query()
        .filter(DnsZone::dns_provider_id.eq(provider.id))
        .get()
        .await?;
    for mut zone in zones {
        laravel::model::update!(zone { dns_provider_id: None::<u64> }).await?;
    }
    let name = provider.name.clone();
    provider.delete().await?;

    audit::record(
        Some(&user),
        "dns.provider_deleted",
        &format!("Deleted DNS provider '{}'", name),
    )
    .await?;

    Ok(Redirect::to("/admin/dns").with("status", "DNS provider was deleted."))
}
