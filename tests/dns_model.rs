use app::models::{
    DnsCredential, DnsProvider, DnsRecord, DnsSyncLog, DnsZone, Domain, DomainAssignment, Tenant, Website,
};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn dns_model_covers_providers_zones_records_and_assignments(app: Application) -> laravel::Result<()> {
    let _ = &app;

    let tenant = create!(Tenant {
        parent_id: None,
        name: "DNS Tenant",
        slug: "dns-tenant",
        owner_id: None,
        status: "active",
    })
    .await?;

    let site = create!(Website {
        tenant_id: tenant.id,
        name: "DNS Site",
        slug: "dns-site",
        website_type: "static",
        document_root: "public",
        status: "pending",
    })
    .await?;

    let domain = create!(Domain {
        website_id: site.id,
        tenant_id: tenant.id,
        name: "dns.example.com",
        kind: "primary",
        status: "active",
        ssl_enabled: false,
    })
    .await?;

    create!(DomainAssignment {
        domain_id: domain.id,
        website_id: site.id,
        role: "primary",
        status: "active",
    })
    .await?;

    let provider = create!(DnsProvider {
        name: "Internal DNS",
        driver: "powerdns",
        endpoint: Some("http://127.0.0.1:8081".to_owned()),
        status: "active",
    })
    .await?;

    create!(DnsCredential {
        dns_provider_id: provider.id,
        name: Some("Primary key".to_owned()),
        secret_encrypted: Some("encrypted".to_owned()),
        status: "active",
    })
    .await?;

    let zone = create!(DnsZone {
        domain_id: domain.id,
        dns_provider_id: Some(provider.id),
        name: "dns.example.com",
        status: "ready",
        managed_rrsets: None::<String>,
    })
    .await?;

    let record = create!(DnsRecord {
        dns_zone_id: zone.id,
        name: "www",
        record_type: "A",
        content: "203.0.113.10".to_owned(),
        ttl: 300,
        priority: None,
        status: "active",
    })
    .await?;
    assert_eq!(record.record_type, "A");

    create!(DnsSyncLog {
        dns_zone_id: zone.id,
        status: "completed",
        message: Some("Zone synced".to_owned()),
        synced_at: Some(laravel::now()),
    })
    .await?;

    assert_eq!(
        DomainAssignment::query()
            .filter(DomainAssignment::domain_id.eq(domain.id))
            .count()
            .await?,
        1
    );
    assert_eq!(
        DnsCredential::query()
            .filter(DnsCredential::dns_provider_id.eq(provider.id))
            .count()
            .await?,
        1
    );
    assert_eq!(
        DnsZone::query()
            .filter(DnsZone::domain_id.eq(domain.id))
            .count()
            .await?,
        1
    );
    assert_eq!(
        DnsRecord::query()
            .filter(DnsRecord::record_type.eq("A"))
            .count()
            .await?,
        1
    );
    assert_eq!(
        DnsSyncLog::query()
            .filter(DnsSyncLog::dns_zone_id.eq(zone.id))
            .count()
            .await?,
        1
    );

    Ok(())
}
