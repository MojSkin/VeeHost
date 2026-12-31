use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use app::models::{
    DnsCredential, DnsProvider, DnsRecord, DnsSyncLog, DnsZone, Domain, Role, Tenant, User, Website,
};
use app::support::permissions as catalog;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn unique_id() -> u64 {
    let n = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64;
    50_000_000 + (t % 1_000_000_000) + n
}

async fn admin() -> laravel::Result<User> {
    let user = User::factory().create().await?;
    let role = Role::query().filter(Role::name.eq(catalog::ADMIN_ROLE)).first_or_fail().await?;
    user.roles().attach(role.id).await?;
    Ok(user)
}

async fn customer() -> laravel::Result<User> {
    let user = User::factory().create().await?;
    let role = Role::query()
        .filter(Role::name.eq(catalog::CUSTOMER_ROLE))
        .first_or_fail()
        .await?;
    user.roles().attach(role.id).await?;
    Ok(user)
}

async fn site(user: &User) -> laravel::Result<(Website, Domain)> {
    let id = unique_id();
    let tenant = create!(Tenant {
        parent_id: None,
        name: format!("DNS Tenant {id}"),
        slug: format!("dns-tenant-{id}"),
        owner_id: Some(user.id),
        status: "active",
    })
    .await?;

    let website = create!(Website {
        tenant_id: tenant.id,
        owner_id: Some(user.id),
        name: format!("DNS Site {id}"),
        slug: format!("dns-site-{id}"),
        primary_domain: None,
        website_type: "static",
        document_root: "public",
        status: "active",
    })
    .await?;

    let domain = create!(Domain {
        website_id: website.id,
        tenant_id: tenant.id,
        name: format!("zone-{id}.example.com"),
        kind: "primary",
        status: "active",
        ssl_enabled: false,
    })
    .await?;

    Ok((website, domain))
}

#[derive(Clone, Debug)]
struct RecordedRequest {
    method: String,
    path: String,
    api_key: Option<String>,
    body: String,
}

struct MockPowerDns {
    endpoint: String,
    requests: Arc<Mutex<Vec<RecordedRequest>>>,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl MockPowerDns {
    fn start(existing_rrsets: Value) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        listener.set_nonblocking(true).expect("nonblocking");
        let endpoint = format!("http://{}", listener.local_addr().expect("addr"));
        let requests: Arc<Mutex<Vec<RecordedRequest>>> = Arc::new(Mutex::new(Vec::new()));
        let state: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(
            existing_rrsets.as_array().cloned().unwrap_or_default(),
        ));
        let stop = Arc::new(AtomicBool::new(false));
        let thread_requests = Arc::clone(&requests);
        let thread_stop = Arc::clone(&stop);
        let handle = std::thread::spawn(move || {
            while !thread_stop.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((stream, _)) => handle_connection(stream, &thread_requests, &state),
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
        });
        Self {
            endpoint,
            requests,
            stop,
            handle: Some(handle),
        }
    }

    fn requests(&self) -> Vec<RecordedRequest> {
        self.requests.lock().expect("lock").clone()
    }
}

impl Drop for MockPowerDns {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn handle_connection(
    mut stream: TcpStream,
    requests: &Arc<Mutex<Vec<RecordedRequest>>>,
    state: &Arc<Mutex<Vec<Value>>>,
) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 1024];
    let mut header_end = None;
    while header_end.is_none() {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(count) => {
                buffer.extend_from_slice(&chunk[..count]);
                header_end = buffer.windows(4).position(|window| window == b"\r\n\r\n");
            }
            Err(_) => return,
        }
    }
    let Some(header_end) = header_end else {
        return;
    };
    let head = String::from_utf8_lossy(&buffer[..header_end]).to_string();
    let mut lines = head.split("\r\n");
    let request_line = lines.next().unwrap_or_default();
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_owned();
    let path = parts.next().unwrap_or_default().to_owned();
    let mut content_length = 0usize;
    let mut api_key = None;
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            let name = name.trim().to_ascii_lowercase();
            let value = value.trim();
            if name == "content-length" {
                content_length = value.parse().unwrap_or(0);
            } else if name == "x-api-key" {
                api_key = Some(value.to_owned());
            }
        }
    }
    let mut body_bytes = buffer[header_end + 4..].to_vec();
    while body_bytes.len() < content_length {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(count) => body_bytes.extend_from_slice(&chunk[..count]),
            Err(_) => break,
        }
    }
    let body = String::from_utf8_lossy(&body_bytes[..body_bytes.len().min(content_length)]).to_string();
    requests.lock().expect("lock").push(RecordedRequest {
        method: method.clone(),
        path,
        api_key,
        body: body.clone(),
    });

    let payload = if method == "GET" {
        let rrsets = state.lock().expect("lock").clone();
        serde_json::json!({ "rrsets": rrsets }).to_string()
    } else {
        if let Ok(parsed) = serde_json::from_str::<Value>(&body)
            && let Some(updates) = parsed["rrsets"].as_array()
        {
            let mut rrsets = state.lock().expect("lock");
            for update in updates {
                let name = update["name"].as_str().unwrap_or_default();
                let record_type = update["type"].as_str().unwrap_or_default();
                rrsets.retain(|rrset| !(rrset["name"] == name && rrset["type"] == record_type));
                if update["changetype"] == "REPLACE" {
                    rrsets.push(update.clone());
                }
            }
        }
        "{}".to_owned()
    };
    let status = "200 OK";
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
        payload.len()
    );
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
}

async fn provider(endpoint: &str, api_key: &str) -> laravel::Result<DnsProvider> {
    let provider = create!(DnsProvider {
        name: "PowerDNS Test",
        driver: "powerdns",
        endpoint: Some(endpoint.to_owned()),
        status: "active",
    })
    .await?;
    let encrypted = laravel::crypt::encrypt_string(api_key)?;
    create!(DnsCredential {
        dns_provider_id: provider.id,
        name: Some("API key".to_owned()),
        secret_encrypted: Some(encrypted),
        status: "active",
    })
    .await?;
    Ok(provider)
}

#[laravel::test]
async fn customers_manage_dns_zones_and_records_for_their_website(app: Application) -> laravel::Result<()> {
    let owner = customer().await?;
    let other = customer().await?;
    let (website, domain) = site(&owner).await?;

    app.post(format!("/websites/{}/dns/zones", website.id))
        .acting_as(&owner)
        .form([("domain_id", domain.id.to_string())])
        .await
        .assert_redirect_to(&format!("/websites/{}/dns", website.id));

    let zone = DnsZone::query()
        .filter(DnsZone::domain_id.eq(domain.id))
        .first_or_fail()
        .await?;
    assert_eq!(zone.name, domain.name);
    assert_eq!(zone.status, "pending");

    // A second zone for the same domain is rejected.
    let dns_page = format!("/websites/{}/dns", website.id);
    app.post(format!("/websites/{}/dns/zones", website.id))
        .acting_as(&owner)
        .from(dns_page.as_str())
        .form([("domain_id", domain.id.to_string())])
        .await
        .assert_redirect_back_with_errors(&["domain_id"]);

    app.post(format!("/dns-zones/{}/records", zone.id))
        .acting_as(&owner)
        .form([
            ("name", "www"),
            ("record_type", "a"),
            ("content", "203.0.113.10"),
            ("ttl", "300"),
        ])
        .await
        .assert_redirect_to(&format!("/websites/{}/dns", website.id));

    app.post(format!("/dns-zones/{}/records", zone.id))
        .acting_as(&owner)
        .from(dns_page.as_str())
        .form([
            ("name", "../bad"),
            ("record_type", "A"),
            ("content", "203.0.113.11"),
        ])
        .await
        .assert_redirect_back_with_errors(&["name"]);

    app.post(format!("/dns-zones/{}/records", zone.id))
        .acting_as(&owner)
        .from(dns_page.as_str())
        .form([
            ("name", "@"),
            ("record_type", "MX"),
            ("content", "mail.example.com"),
        ])
        .await
        .assert_redirect_back_with_errors(&["priority"]);

    app.post(format!("/dns-zones/{}/records", zone.id))
        .acting_as(&owner)
        .from(dns_page.as_str())
        .form([
            ("name", "@"),
            ("record_type", "SOA"),
            ("content", "ns1.example.com"),
        ])
        .await
        .assert_redirect_back_with_errors(&["record_type"]);

    app.post(format!("/dns-zones/{}/records", zone.id))
        .acting_as(&owner)
        .form([
            ("name", "@"),
            ("record_type", "MX"),
            ("content", "mail.example.com"),
            ("priority", "10"),
        ])
        .await
        .assert_redirect_to(&format!("/websites/{}/dns", website.id));

    let records = DnsRecord::query()
        .filter(DnsRecord::dns_zone_id.eq(zone.id))
        .order_by(DnsRecord::id.asc())
        .get()
        .await?;
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].record_type, "A");
    assert_eq!(records[1].priority, Some(10));

    let page = app
        .get(format!("/websites/{}/dns", website.id))
        .acting_as(&owner)
        .await
        .assert_inertia();
    assert_eq!(page.prop("zones.0.name").and_then(|value| value.as_str()), Some(domain.name.as_str()));
    assert_eq!(page.prop("zones.0.records.0.name").and_then(|value| value.as_str()), Some("www"));
    assert_eq!(page.prop("canManage").and_then(|value| value.as_bool()), Some(true));

    // Another customer cannot touch the zone or its records.
    app.post(format!("/dns-zones/{}/records", zone.id))
        .acting_as(&other)
        .form([
            ("name", "evil"),
            ("record_type", "A"),
            ("content", "198.51.100.1"),
        ])
        .await
        .assert_forbidden();
    app.post(format!("/dns-zones/{}/sync", zone.id))
        .acting_as(&other)
        .await
        .assert_forbidden();
    app.post(format!("/dns-records/{}/delete", records[0].id))
        .acting_as(&other)
        .await
        .assert_forbidden();
    app.post(format!("/dns-zones/{}/delete", zone.id))
        .acting_as(&other)
        .await
        .assert_forbidden();

    app.post(format!("/dns-records/{}/delete", records[0].id))
        .acting_as(&owner)
        .await
        .assert_redirect_to(&format!("/websites/{}/dns", website.id));
    assert_eq!(
        DnsRecord::query().filter(DnsRecord::dns_zone_id.eq(zone.id)).count().await?,
        1
    );

    app.post(format!("/dns-zones/{}/delete", zone.id))
        .acting_as(&owner)
        .await
        .assert_redirect_to(&format!("/websites/{}/dns", website.id));
    assert_eq!(
        DnsZone::query().filter(DnsZone::domain_id.eq(domain.id)).count().await?,
        0
    );

    Ok(())
}

#[laravel::test]
async fn admins_create_powerdns_providers_and_validate_admin_access(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let customer = customer().await?;

    app.get("/admin/dns").acting_as(&customer).await.assert_forbidden();
    app.post("/admin/dns/providers")
        .acting_as(&customer)
        .form([("name", "Nope"), ("driver", "powerdns")])
        .await
        .assert_forbidden();

    app.post("/admin/dns/providers")
        .acting_as(&admin)
        .from("/admin/dns")
        .form([("name", "Bad"), ("driver", "cloudflare")])
        .await
        .assert_redirect_back_with_errors(&["driver"]);

    app.post("/admin/dns/providers")
        .acting_as(&admin)
        .from("/admin/dns")
        .form([("name", "Bad"), ("driver", "powerdns"), ("endpoint", "ftp://example.com")])
        .await
        .assert_redirect_back_with_errors(&["endpoint"]);

    app.post("/admin/dns/providers")
        .acting_as(&admin)
        .form([
            ("name", "Internal PowerDNS"),
            ("driver", "powerdns"),
            ("endpoint", "http://127.0.0.1:8081"),
            ("api_key", "secret-key"),
        ])
        .await
        .assert_redirect_to("/admin/dns");

    let provider = DnsProvider::query()
        .filter(DnsProvider::name.eq("Internal PowerDNS"))
        .first_or_fail()
        .await?;
    assert_eq!(provider.driver, "powerdns");
    assert_eq!(provider.endpoint.as_deref(), Some("http://127.0.0.1:8081"));

    let credential = DnsCredential::query()
        .filter(DnsCredential::dns_provider_id.eq(provider.id))
        .first_or_fail()
        .await?;
    let secret = credential.secret_encrypted.clone().expect("secret");
    assert_ne!(secret, "secret-key");
    assert_eq!(laravel::crypt::decrypt_string(&secret)?, "secret-key");

    let page = app.get("/admin/dns").acting_as(&admin).await.assert_inertia();
    assert_eq!(page.prop("providers.0.name").and_then(|value| value.as_str()), Some("Internal PowerDNS"));
    assert_eq!(page.prop("providers.0.endpoint").and_then(|value| value.as_str()), Some("http://127.0.0.1:8081"));
    assert_eq!(page.prop("providers.0.has_api_key").and_then(|value| value.as_bool()), Some(true));
    assert_eq!(page.prop("canManage").and_then(|value| value.as_bool()), Some(true));

    app.post(format!("/admin/dns/providers/{}/delete", provider.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/dns");
    assert_eq!(DnsProvider::query().filter(DnsProvider::id.eq(provider.id)).count().await?, 0);
    assert_eq!(
        DnsCredential::query()
            .filter(DnsCredential::dns_provider_id.eq(provider.id))
            .count()
            .await?,
        0
    );

    Ok(())
}

#[laravel::test]
async fn syncing_a_zone_pushes_rrsets_and_deletes_removed_records(app: Application) -> laravel::Result<()> {
    let owner = customer().await?;
    let (website, domain) = site(&owner).await?;
    let mock = MockPowerDns::start(serde_json::json!([
        { "name": "old.example.com.", "type": "A", "records": [{ "content": "198.51.100.9" }] },
        { "name": "manual.example.com.", "type": "A", "records": [{ "content": "198.51.100.77" }] },
        { "name": "example.com.", "type": "SOA", "records": [] },
        { "name": "example.com.", "type": "NS", "records": [] }
    ]));
    let provider = provider(&mock.endpoint, "pdns-secret").await?;

    // The previous successful sync wrote old.example.com, so the panel owns it.
    // manual.example.com was added directly in PowerDNS and must stay untouched.
    let zone = create!(DnsZone {
        domain_id: domain.id,
        dns_provider_id: Some(provider.id),
        name: domain.name.as_str(),
        status: "pending",
        managed_rrsets: Some(
            serde_json::json!([{ "name": "old.example.com.", "type": "A" }]).to_string(),
        ),
    })
    .await?;
    create!(DnsRecord {
        dns_zone_id: zone.id,
        name: "www",
        record_type: "A",
        content: "203.0.113.10",
        ttl: 300,
        priority: None,
        status: "active",
    })
    .await?;
    let root = create!(DnsRecord {
        dns_zone_id: zone.id,
        name: "@",
        record_type: "MX",
        content: "mail.example.com",
        ttl: 300,
        priority: Some(10),
        status: "active",
    })
    .await?;

    app.post(format!("/dns-zones/{}/sync", zone.id))
        .acting_as(&owner)
        .await
        .assert_redirect_to(&format!("/websites/{}/dns", website.id));

    let logs = DnsSyncLog::query()
        .filter(DnsSyncLog::dns_zone_id.eq(zone.id))
        .get()
        .await?;
    if logs.first().map(|log| log.status.as_str()) != Some("completed") {
        panic!("unexpected sync log: {:?}", logs.first().map(|log| (log.status.clone(), log.message.clone())));
    }
    let requests = mock.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].method, "GET");
    assert_eq!(
        requests[0].path,
        format!("/api/v1/servers/localhost/zones/{}", urlencoding::encode(&format!("{}.", zone.name)))
    );
    assert_eq!(requests[0].api_key.as_deref(), Some("pdns-secret"));
    assert_eq!(requests[1].method, "PATCH");
    assert_eq!(requests[1].path, requests[0].path);
    assert_eq!(requests[1].api_key.as_deref(), Some("pdns-secret"));

    let payload: Value = serde_json::from_str(&requests[1].body).expect("patch payload");
    let rrsets = payload["rrsets"].as_array().expect("rrsets");
    let www = rrsets
        .iter()
        .find(|rrset| rrset["name"] == format!("www.{}.", zone.name) && rrset["type"] == "A")
        .expect("www A rrset");
    assert_eq!(www["changetype"], "REPLACE");
    assert_eq!(www["ttl"], 300);
    assert_eq!(www["records"][0]["content"], "203.0.113.10");
    let mx = rrsets
        .iter()
        .find(|rrset| rrset["name"] == format!("{}.", zone.name) && rrset["type"] == "MX")
        .expect("mx rrset");
    assert_eq!(mx["records"][0]["content"], "10 mail.example.com.");
    let deleted = rrsets
        .iter()
        .find(|rrset| rrset["name"] == "old.example.com." && rrset["type"] == "A")
        .expect("old record delete");
    assert_eq!(deleted["changetype"], "DELETE");
    assert!(!rrsets.iter().any(|rrset| rrset["type"] == "SOA"));
    assert!(!rrsets.iter().any(|rrset| rrset["name"] == "example.com." && rrset["type"] == "NS"));
    // A manual record that the panel did not create is never sent as DELETE or REPLACE.
    assert!(
        !rrsets
            .iter()
            .any(|rrset| rrset["name"] == "manual.example.com."),
        "manual record must stay untouched"
    );

    let zone = DnsZone::query().filter(DnsZone::id.eq(zone.id)).first_or_fail().await?;
    assert_eq!(zone.status, "active");
    let managed = zone.managed_rrsets.as_deref().expect("managed rrset snapshot");
    assert!(managed.contains("www.") && managed.contains("example.com."));
    assert!(!managed.contains("manual.example.com."));
    let logs = DnsSyncLog::query()
        .filter(DnsSyncLog::dns_zone_id.eq(zone.id))
        .get()
        .await?;
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].status, "completed");
    assert!(logs[0].synced_at.is_some());

    // Removing a record makes the next sync delete its rrset.
    let _ = mock.requests();
    app.post(format!("/dns-records/{}/delete", root.id))
        .acting_as(&owner)
        .await
        .assert_redirect_to(&format!("/websites/{}/dns", website.id));
    let before = mock.requests().len();
    app.post(format!("/dns-zones/{}/sync", zone.id))
        .acting_as(&owner)
        .await
        .assert_redirect_to(&format!("/websites/{}/dns", website.id));
    let requests = mock.requests();
    let patch = requests
        .iter()
        .skip(before)
        .find(|request| request.method == "PATCH")
        .expect("second patch");
    let payload: Value = serde_json::from_str(&patch.body).expect("patch payload");
    let rrsets = payload["rrsets"].as_array().expect("rrsets");
    let deleted_mx = rrsets
        .iter()
        .find(|rrset| rrset["name"] == format!("{}.", zone.name) && rrset["type"] == "MX")
        .expect("deleted mx rrset");
    assert_eq!(deleted_mx["changetype"], "DELETE");
    assert!(
        !rrsets
            .iter()
            .any(|rrset| rrset["name"] == "manual.example.com."),
        "manual record must stay untouched after second sync"
    );

    Ok(())
}

#[laravel::test]
async fn failed_sync_is_logged_and_marks_the_zone_failed(app: Application) -> laravel::Result<()> {
    let owner = customer().await?;
    let (website, domain) = site(&owner).await?;

    // No active provider configured at all.
    let zone = create!(DnsZone {
        domain_id: domain.id,
        dns_provider_id: None,
        name: domain.name.as_str(),
        status: "pending",
        managed_rrsets: None::<String>,
    })
    .await?;
    app.post(format!("/dns-zones/{}/sync", zone.id))
        .acting_as(&owner)
        .await
        .assert_redirect_to(&format!("/websites/{}/dns", website.id));
    let zone = DnsZone::query().filter(DnsZone::id.eq(zone.id)).first_or_fail().await?;
    assert_eq!(zone.status, "failed");
    let logs = DnsSyncLog::query()
        .filter(DnsSyncLog::dns_zone_id.eq(zone.id))
        .get()
        .await?;
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].status, "failed");

    // A provider without an endpoint fails without sending a request.
    let provider = create!(DnsProvider {
        name: "No endpoint",
        driver: "powerdns",
        endpoint: None,
        status: "active",
    })
    .await?;
    let encrypted = laravel::crypt::encrypt_string("pdns-secret")?;
    create!(DnsCredential {
        dns_provider_id: provider.id,
        name: Some("API key".to_owned()),
        secret_encrypted: Some(encrypted),
        status: "active",
    })
    .await?;
    let mut zone = DnsZone::query().filter(DnsZone::id.eq(zone.id)).first_or_fail().await?;
    laravel::model::update!(zone { dns_provider_id: Some(provider.id) }).await?;

    app.post(format!("/dns-zones/{}/sync", zone.id))
        .acting_as(&owner)
        .await
        .assert_redirect_to(&format!("/websites/{}/dns", website.id));
    let zone = DnsZone::query().filter(DnsZone::id.eq(zone.id)).first_or_fail().await?;
    assert_eq!(zone.status, "failed");
    let logs = DnsSyncLog::query()
        .filter(DnsSyncLog::dns_zone_id.eq(zone.id))
        .order_by(DnsSyncLog::id.asc())
        .get()
        .await?;
    assert_eq!(logs.len(), 2);
    assert_eq!(logs[1].status, "failed");
    assert!(logs[1].message.as_deref().is_some_and(|message| message.contains("endpoint")));

    Ok(())
}

#[laravel::test]
async fn admin_form_provider_is_used_by_http_zone_sync_with_stored_endpoint_and_key(
    app: Application,
) -> laravel::Result<()> {
    let admin = admin().await?;
    let owner = customer().await?;
    let (website, domain) = site(&owner).await?;
    let mock = MockPowerDns::start(serde_json::json!([]));
    let provider_name = format!("HTTP Form PowerDNS {}", unique_id());

    // Create the provider through the admin form, exactly as the panel does.
    app.post("/admin/dns/providers")
        .acting_as(&admin)
        .form([
            ("name", provider_name.as_str()),
            ("driver", "powerdns"),
            ("endpoint", mock.endpoint.as_str()),
            ("api_key", "admin-form-secret"),
        ])
        .await
        .assert_redirect_to("/admin/dns");

    let provider = DnsProvider::query()
        .filter(DnsProvider::name.eq(provider_name.as_str()))
        .first_or_fail()
        .await?;
    assert_eq!(provider.endpoint.as_deref(), Some(mock.endpoint.as_str()));
    let credential = DnsCredential::query()
        .filter(DnsCredential::dns_provider_id.eq(provider.id) & DnsCredential::status.eq("active"))
        .first_or_fail()
        .await?;
    assert_eq!(
        laravel::crypt::decrypt_string(
            credential
                .secret_encrypted
                .as_deref()
                .expect("stored API key")
        )?,
        "admin-form-secret"
    );

    // Create the zone through the HTTP handler and bind it to the new provider.
    app.post(format!("/websites/{}/dns/zones", website.id))
        .acting_as(&owner)
        .form([
            ("domain_id", domain.id.to_string()),
            ("provider_id", provider.id.to_string()),
        ])
        .await
        .assert_redirect_to(&format!("/websites/{}/dns", website.id));
    let zone = DnsZone::query()
        .filter(DnsZone::domain_id.eq(domain.id))
        .first_or_fail()
        .await?;
    assert_eq!(zone.dns_provider_id, Some(provider.id));

    app.post(format!("/dns-zones/{}/records", zone.id))
        .acting_as(&owner)
        .form([
            ("name", "www"),
            ("record_type", "A"),
            ("content", "203.0.113.55"),
            ("ttl", "300"),
        ])
        .await
        .assert_redirect_to(&format!("/websites/{}/dns", website.id));

    // Sync through the HTTP handler; PowerDNS must receive endpoint and key from the form.
    app.post(format!("/dns-zones/{}/sync", zone.id))
        .acting_as(&owner)
        .await
        .assert_redirect_to(&format!("/websites/{}/dns", website.id));

    let zone = DnsZone::query().filter(DnsZone::id.eq(zone.id)).first_or_fail().await?;
    assert_eq!(zone.status, "active");
    let logs = DnsSyncLog::query()
        .filter(DnsSyncLog::dns_zone_id.eq(zone.id))
        .get()
        .await?;
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].status, "completed");

    let requests = mock.requests();
    assert_eq!(requests.len(), 2, "expected GET then PATCH from the HTTP sync");
    let expected_path = format!(
        "/api/v1/servers/localhost/zones/{}",
        urlencoding::encode(&format!("{}.", zone.name))
    );
    assert_eq!(requests[0].method, "GET");
    assert_eq!(requests[0].path, expected_path);
    assert_eq!(requests[0].api_key.as_deref(), Some("admin-form-secret"));
    assert_eq!(requests[1].method, "PATCH");
    assert_eq!(requests[1].path, expected_path);
    assert_eq!(requests[1].api_key.as_deref(), Some("admin-form-secret"));

    let payload: Value = serde_json::from_str(&requests[1].body).expect("patch payload");
    let rrsets = payload["rrsets"].as_array().expect("rrsets");
    let www = rrsets
        .iter()
        .find(|rrset| rrset["name"] == format!("www.{}.", zone.name) && rrset["type"] == "A")
        .expect("www A rrset");
    assert_eq!(www["changetype"], "REPLACE");
    assert_eq!(www["records"][0]["content"], "203.0.113.55");

    Ok(())
}
