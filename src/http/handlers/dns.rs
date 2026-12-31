use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{DnsCredential, DnsProvider, DnsRecord, DnsSyncLog, DnsZone, Domain, User, Website, WebsitePolicy};
use crate::support::{access, audit, dns as dns_support, permissions};

#[laravel::input]
#[validate(authenticated)]
pub struct SaveZone {
    #[validate(required)]
    domain_id: u64,
    provider_id: Option<u64>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct SaveRecord {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required, max_length(16))]
    record_type: String,
    #[validate(required, max_length(2048))]
    content: String,
    ttl: Option<i64>,
    priority: Option<i64>,
}

#[derive(Serialize)]
pub struct RecordRow {
    pub id: u64,
    pub name: String,
    pub record_type: String,
    pub content: String,
    pub ttl: i32,
    pub priority: Option<i32>,
}

#[derive(Serialize)]
pub struct ZoneRow {
    pub id: u64,
    pub domain_id: u64,
    pub name: String,
    pub provider_id: Option<u64>,
    pub provider_name: Option<String>,
    pub status: String,
    pub records: Vec<RecordRow>,
}

#[derive(Serialize)]
pub struct DomainRow {
    pub id: u64,
    pub name: String,
}

#[derive(Serialize)]
pub struct ProviderOption {
    pub id: u64,
    pub name: String,
    pub driver: String,
}

async fn viewable_website(user: &User, website_id: u64) -> laravel::Result<Website> {
    access::authorize(user, permissions::DOMAINS_VIEW).await?;
    let Some(website) = Website::query().filter(Website::id.eq(website_id)).first().await? else {
        return Err(laravel::abort(404));
    };
    if !WebsitePolicy::view(user, &website).await? {
        return Err(laravel::abort(403));
    }
    Ok(website)
}

async fn managed_website(user: &User, website_id: u64) -> laravel::Result<Website> {
    access::authorize(user, permissions::DOMAINS_MANAGE).await?;
    let Some(website) = Website::query().filter(Website::id.eq(website_id)).first().await? else {
        return Err(laravel::abort(404));
    };
    if !WebsitePolicy::manage(user, &website).await? {
        return Err(laravel::abort(403));
    }
    Ok(website)
}

async fn managed_zone(user: &User, zone_id: u64) -> laravel::Result<(DnsZone, Website)> {
    let Some(zone) = DnsZone::query().filter(DnsZone::id.eq(zone_id)).first().await? else {
        return Err(laravel::abort(404));
    };
    let Some(domain) = Domain::query().filter(Domain::id.eq(zone.domain_id)).first().await? else {
        return Err(laravel::abort(404));
    };
    let website = managed_website(user, domain.website_id).await?;
    Ok((zone, website))
}

pub async fn index(user: Authenticated<User>, Params(website_id): Params<u64>) -> laravel::Result<Page> {
    let website = viewable_website(&user, website_id).await?;
    let domains = Domain::query()
        .filter(Domain::website_id.eq(website.id))
        .order_by(Domain::id.asc())
        .get()
        .await?;
    let providers = DnsProvider::query()
        .filter(DnsProvider::status.eq("active"))
        .order_by(DnsProvider::id.asc())
        .get()
        .await?;
    let provider_options: Vec<ProviderOption> = providers
        .iter()
        .map(|provider| ProviderOption {
            id: provider.id,
            name: provider.name.clone(),
            driver: provider.driver.clone(),
        })
        .collect();

    let mut zones = Vec::new();
    for domain in &domains {
        let Some(zone) = DnsZone::query()
            .filter(DnsZone::domain_id.eq(domain.id))
            .first()
            .await?
        else {
            continue;
        };
        let records = DnsRecord::query()
            .filter(DnsRecord::dns_zone_id.eq(zone.id))
            .order_by(DnsRecord::id.asc())
            .get()
            .await?;
        let provider_name = match zone.dns_provider_id {
            Some(provider_id) => providers
                .iter()
                .find(|provider| provider.id == provider_id)
                .map(|provider| provider.name.clone()),
            None => None,
        };
        zones.push(ZoneRow {
            id: zone.id,
            domain_id: zone.domain_id,
            name: zone.name,
            provider_id: zone.dns_provider_id,
            provider_name,
            status: zone.status,
            records: records
                .into_iter()
                .map(|record| RecordRow {
                    id: record.id,
                    name: record.name,
                    record_type: record.record_type,
                    content: record.content,
                    ttl: record.ttl,
                    priority: record.priority,
                })
                .collect(),
        });
    }

    let domain_rows: Vec<DomainRow> = domains
        .into_iter()
        .map(|domain| DomainRow {
            id: domain.id,
            name: domain.name,
        })
        .collect();

    Ok(inertia::render(
        "Websites/Dns",
        props! {
            website => website.id,
            domains => domain_rows,
            zones => zones,
            providers => provider_options,
            canManage => access::has_permission(&user, permissions::DOMAINS_MANAGE).await?,
        },
    ))
}

pub async fn store_zone(
    user: Authenticated<User>,
    Params(website_id): Params<u64>,
    Valid(form): Valid<SaveZone>,
) -> laravel::Result<Redirect> {
    let website = managed_website(&user, website_id).await?;
    let Some(domain) = Domain::query()
        .filter(Domain::id.eq(form.domain_id) & Domain::website_id.eq(website.id))
        .first()
        .await?
    else {
        invalid!(domain_id => "The selected domain does not belong to this website.");
    };

    if DnsZone::query().filter(DnsZone::domain_id.eq(domain.id)).first().await?.is_some() {
        invalid!(domain_id => "A DNS zone already exists for this domain.");
    }

    if let Some(provider_id) = form.provider_id {
        let provider = DnsProvider::query()
            .filter(DnsProvider::id.eq(provider_id) & DnsProvider::status.eq("active"))
            .first()
            .await?;
        if provider.is_none() {
            invalid!(provider_id => "The selected DNS provider is not available.");
        }
    }

    let zone = create!(DnsZone {
        domain_id: domain.id,
        dns_provider_id: form.provider_id,
        name: domain.name.as_str(),
        status: "pending",
        managed_rrsets: None::<String>,
    })
    .await?;

    audit::record(
        Some(&user),
        "dns.zone_created",
        &format!("Created DNS zone '{}' for website '{}'", zone.name, website.name),
    )
    .await?;

    Ok(Redirect::to(&format!("/websites/{}/dns", website.id)).with("status", "DNS zone was created."))
}

pub async fn destroy_zone(user: Authenticated<User>, Params(zone_id): Params<u64>) -> laravel::Result<Redirect> {
    let (zone, website) = managed_zone(&user, zone_id).await?;
    let records = DnsRecord::query().filter(DnsRecord::dns_zone_id.eq(zone.id)).get().await?;
    for record in records {
        record.delete().await?;
    }
    let logs = DnsSyncLog::query().filter(DnsSyncLog::dns_zone_id.eq(zone.id)).get().await?;
    for log in logs {
        log.delete().await?;
    }
    let name = zone.name.clone();
    zone.delete().await?;

    audit::record(
        Some(&user),
        "dns.zone_deleted",
        &format!("Deleted DNS zone '{}' for website '{}'", name, website.name),
    )
    .await?;

    Ok(Redirect::to(&format!("/websites/{}/dns", website.id)).with("status", "DNS zone was deleted."))
}

pub async fn store_record(
    user: Authenticated<User>,
    Params(zone_id): Params<u64>,
    Valid(form): Valid<SaveRecord>,
) -> laravel::Result<Redirect> {
    let (zone, website) = managed_zone(&user, zone_id).await?;
    let name = form.name.trim().to_owned();
    if !dns_support::valid_record_name(&name) {
        invalid!(name => "The record name is not valid.");
    }
    let record_type = form.record_type.trim().to_ascii_uppercase();
    if !dns_support::valid_record_type(&record_type) {
        invalid!(record_type => "The record type is not supported.");
    }
    let content = form.content.trim().to_owned();
    if !dns_support::valid_record_content(&content) {
        invalid!(content => "The record content is not valid.");
    }
    let ttl = form.ttl.unwrap_or(300);
    if !dns_support::valid_ttl(ttl) {
        invalid!(ttl => "The TTL must be between 60 and 86400 seconds.");
    }
    if !dns_support::valid_priority(form.priority) {
        invalid!(priority => "The priority must be between 0 and 65535.");
    }
    if record_type == "MX" && form.priority.is_none() {
        invalid!(priority => "MX records require a priority.");
    }

    create!(DnsRecord {
        dns_zone_id: zone.id,
        name: name.as_str(),
        record_type: &record_type,
        content: content.as_str(),
        ttl: ttl as i32,
        priority: form.priority.map(|value| value as i32),
        status: "active",
    })
    .await?;

    audit::record(
        Some(&user),
        "dns.record_created",
        &format!("Added {} record '{}' to DNS zone '{}' for website '{}'", record_type, name, zone.name, website.name),
    )
    .await?;

    Ok(Redirect::to(&format!("/websites/{}/dns", website.id)).with("status", "DNS record was created."))
}

pub async fn destroy_record(user: Authenticated<User>, Params(record_id): Params<u64>) -> laravel::Result<Redirect> {
    let Some(record) = DnsRecord::query().filter(DnsRecord::id.eq(record_id)).first().await? else {
        return Err(laravel::abort(404));
    };
    let (zone, website) = managed_zone(&user, record.dns_zone_id).await?;
    let label = format!("{} {}", record.record_type, record.name);
    record.delete().await?;

    audit::record(
        Some(&user),
        "dns.record_deleted",
        &format!("Deleted DNS record '{}' from zone '{}' for website '{}'", label, zone.name, website.name),
    )
    .await?;

    Ok(Redirect::to(&format!("/websites/{}/dns", website.id)).with("status", "DNS record was deleted."))
}

pub async fn sync_zone(user: Authenticated<User>, Params(zone_id): Params<u64>) -> laravel::Result<Redirect> {
    let (mut zone, website) = managed_zone(&user, zone_id).await?;
    let provider = match zone.dns_provider_id {
        Some(provider_id) => DnsProvider::query().filter(DnsProvider::id.eq(provider_id)).first().await?,
        None => DnsProvider::query()
            .filter(DnsProvider::driver.eq("powerdns") & DnsProvider::status.eq("active"))
            .order_by(DnsProvider::id.asc())
            .first()
            .await?,
    };

    let result = match provider {
        Some(ref provider) => {
            let credential = DnsCredential::query()
                .filter(
                    DnsCredential::dns_provider_id.eq(provider.id)
                        & DnsCredential::status.eq("active"),
                )
                .order_by(DnsCredential::id.desc())
                .first()
                .await?;
            match credential {
                Some(credential) => dns_support::sync_zone(&mut zone, provider, &credential).await,
                None => Err("The DNS provider has no active API key.".to_owned()),
            }
        }
        None => Err("No active PowerDNS provider is configured.".to_owned()),
    };

    let now: Timestamp = laravel::now().into();
    match result {
        Ok(()) => {
            create!(DnsSyncLog {
                dns_zone_id: zone.id,
                status: "completed",
                message: Some("Zone synchronized with PowerDNS."),
                synced_at: Some(now),
            })
            .await?;
            update!(zone { status: "active" }).await?;
            audit::record(
                Some(&user),
                "dns.zone_synced",
                &format!("Synced DNS zone '{}' for website '{}'", zone.name, website.name),
            )
            .await?;
            Ok(Redirect::to(&format!("/websites/{}/dns", website.id)).with("status", "DNS zone was synchronized."))
        }
        Err(message) => {
            create!(DnsSyncLog {
                dns_zone_id: zone.id,
                status: "failed",
                message: Some(message.as_str()),
                synced_at: None::<Timestamp>,
            })
            .await?;
            update!(zone { status: "failed" }).await?;
            audit::record(
                Some(&user),
                "dns.zone_sync_failed",
                &format!("DNS sync failed for zone '{}': {}", zone.name, message),
            )
            .await?;
            Ok(Redirect::to(&format!("/websites/{}/dns", website.id))
                .with("status", format!("DNS sync failed: {message}")))
        }
    }
}
