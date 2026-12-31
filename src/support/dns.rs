use std::collections::BTreeMap;

use laravel::model::update;
use serde_json::{Value, json};

use crate::models::{DnsCredential, DnsProvider, DnsRecord, DnsZone};
use crate::support::web_server;

pub const RECORD_TYPES: &[&str] = &["A", "AAAA", "CNAME", "MX", "TXT", "NS"];

pub fn valid_record_name(name: &str) -> bool {
    let name = name.trim();
    if name.is_empty() || name == "@" {
        return true;
    }
    if name == "*" {
        return true;
    }
    if name.len() > 253 || name.starts_with('.') || name.ends_with('.') {
        return false;
    }
    name.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && label
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '-' || character == '_')
    })
}

pub fn valid_record_type(record_type: &str) -> bool {
    RECORD_TYPES.contains(&record_type)
}

pub fn valid_record_content(content: &str) -> bool {
    let content = content.trim();
    !content.is_empty()
        && content.len() <= 2048
        && !content.chars().any(|character| character.is_control() || character == '\0')
}

pub fn valid_ttl(ttl: i64) -> bool {
    (60..=86_400).contains(&ttl)
}

pub fn valid_priority(priority: Option<i64>) -> bool {
    priority.is_none_or(|value| (0..=65_535).contains(&value))
}

pub fn valid_provider_driver(driver: &str) -> bool {
    driver == "powerdns"
}

pub fn valid_endpoint(endpoint: &str) -> bool {
    let endpoint = endpoint.trim();
    (endpoint.starts_with("http://") || endpoint.starts_with("https://")) && endpoint.len() <= 500
}

/// Fully qualified record name with trailing dot.
pub fn fqdn(zone_name: &str, record_name: &str) -> String {
    let zone = zone_name.trim().trim_end_matches('.');
    let name = record_name.trim().trim_end_matches('.');
    if name.is_empty() || name == "@" {
        format!("{zone}.")
    } else {
        format!("{name}.{zone}.")
    }
}

fn qualified_content(record_type: &str, content: &str, priority: Option<i32>) -> String {
    let content = content.trim();
    match record_type {
        "MX" => {
            let host = if content.ends_with('.') {
                content.to_owned()
            } else {
                format!("{content}.")
            };
            format!("{} {host}", priority.unwrap_or(10))
        }
        "CNAME" | "NS" => {
            if content.ends_with('.') {
                content.to_owned()
            } else {
                format!("{content}.")
            }
        }
        "TXT" => {
            if content.starts_with('"') && content.ends_with('"') && content.len() >= 2 {
                content.to_owned()
            } else {
                format!("\"{}\"", content.replace('\\', "\\\\").replace('"', "\\\""))
            }
        }
        _ => content.to_owned(),
    }
}

pub struct RecordInput<'a> {
    pub name: &'a str,
    pub record_type: &'a str,
    pub content: &'a str,
    pub ttl: i32,
    pub priority: Option<i32>,
}

/// Build PowerDNS RRsets grouped by name and type.
pub fn powerdns_rrsets(zone_name: &str, records: &[DnsRecord]) -> Vec<Value> {
    let inputs: Vec<RecordInput<'_>> = records
        .iter()
        .map(|record| RecordInput {
            name: record.name.as_str(),
            record_type: record.record_type.as_str(),
            content: record.content.as_str(),
            ttl: record.ttl,
            priority: record.priority,
        })
        .collect();
    powerdns_rrsets_from(zone_name, &inputs)
}

fn powerdns_rrsets_from(zone_name: &str, records: &[RecordInput<'_>]) -> Vec<Value> {
    let mut grouped: BTreeMap<(String, String), (i32, Vec<String>)> = BTreeMap::new();
    for record in records {
        if !valid_record_type(record.record_type) || !valid_record_content(record.content) {
            continue;
        }
        let name = fqdn(zone_name, record.name);
        let content = qualified_content(record.record_type, record.content, record.priority);
        let entry = grouped
            .entry((name, record.record_type.to_owned()))
            .or_insert((record.ttl, Vec::new()));
        entry.0 = entry.0.min(record.ttl);
        if !entry.1.contains(&content) {
            entry.1.push(content);
        }
    }

    grouped
        .into_iter()
        .map(|((name, record_type), (ttl, contents))| {
            json!({
                "name": name,
                "type": record_type,
                "ttl": ttl,
                "changetype": "REPLACE",
                "records": contents
                    .into_iter()
                    .map(|content| json!({ "content": content, "disabled": false }))
                    .collect::<Vec<_>>(),
            })
        })
        .collect()
}

fn rrset_keys(rrsets: &[Value]) -> Vec<(String, String)> {
    rrsets
        .iter()
        .filter_map(|rrset| {
            Some((
                rrset.get("name")?.as_str()?.to_owned(),
                rrset.get("type")?.as_str()?.to_owned(),
            ))
        })
        .collect()
}

/// Parse the snapshot of RRsets that the panel wrote during the last successful sync.
fn managed_rrset_keys(zone: &DnsZone) -> Vec<(String, String)> {
    zone.managed_rrsets
        .as_deref()
        .and_then(|raw| serde_json::from_str::<Vec<Value>>(raw).ok())
        .map(|rrsets| rrset_keys(&rrsets))
        .unwrap_or_default()
}

fn managed_rrsets_json(desired: &[Value]) -> String {
    let rows: Vec<Value> = rrset_keys(desired)
        .into_iter()
        .map(|(name, record_type)| json!({ "name": name, "type": record_type }))
        .collect();
    Value::Array(rows).to_string()
}

/// Deleted RRsets needed to remove records that no longer exist in the control plane.
///
/// Only RRsets in `managed` are candidates for deletion. `managed` is the snapshot of
/// RRsets that this panel wrote on the previous sync. Manual records added directly in
/// PowerDNS (or records that existed before the zone was first synced) are never deleted.
/// SOA and apex NS records are always protected.
pub fn powerdns_deletes(
    zone_name: &str,
    existing: &Value,
    desired: &[Value],
    managed: &[(String, String)],
) -> Vec<Value> {
    let desired_keys = rrset_keys(desired);
    let mut deletes = Vec::new();
    if let Some(rrsets) = existing.get("rrsets").and_then(|value| value.as_array()) {
        for rrset in rrsets {
            let Some(name) = rrset.get("name").and_then(|value| value.as_str()) else {
                continue;
            };
            let Some(record_type) = rrset.get("type").and_then(|value| value.as_str()) else {
                continue;
            };
            let zone_apex = fqdn(zone_name, "@");
            if record_type == "SOA" || (name == zone_apex && record_type == "NS") {
                continue;
            }
            let key = (name.to_owned(), record_type.to_owned());
            if !managed.contains(&key) || desired_keys.contains(&key) {
                continue;
            }
            deletes.push(json!({
                "name": name,
                "type": record_type,
                "changetype": "DELETE",
            }));
        }
    }
    deletes
}

/// Push one zone and its records to the configured PowerDNS API.
pub async fn sync_zone(zone: &mut DnsZone, provider: &DnsProvider, credential: &DnsCredential) -> Result<(), String> {
    if provider.driver != "powerdns" {
        return Err("Unsupported DNS provider driver.".to_owned());
    }
    let endpoint = provider
        .endpoint
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "The DNS provider has no endpoint.".to_owned())?;
    if !valid_endpoint(endpoint) {
        return Err("The DNS provider endpoint is not valid.".to_owned());
    }
    let api_key = credential
        .secret_encrypted
        .as_deref()
        .and_then(|value| laravel::crypt::decrypt_string(value).ok())
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| "The DNS provider has no active API key.".to_owned())?;

    let zone_name = zone.name.trim().trim_end_matches('.');
    if !web_server::valid_domain(zone_name) {
        return Err("The DNS zone name is not valid.".to_owned());
    }
    let zone_fqdn = format!("{zone_name}.");
    let url = format!(
        "{}/api/v1/servers/localhost/zones/{}",
        endpoint.trim_end_matches('/'),
        urlencoding::encode(&zone_fqdn)
    );

    let existing: Value = match ureq::get(&url).header("X-API-Key", &api_key).call() {
        Ok(mut response) => {
            if !response.status().is_success() {
                return Err(format!("PowerDNS returned status {}.", response.status()));
            }
            let body = response.body_mut().read_to_string().map_err(|error| error.to_string())?;
            serde_json::from_str(&body).unwrap_or_else(|_| json!({}))
        }
        Err(error) => return Err(format!("PowerDNS request failed: {error}")),
    };

    let records = DnsRecord::query()
        .filter(DnsRecord::dns_zone_id.eq(zone.id) & DnsRecord::status.eq("active"))
        .order_by(DnsRecord::id.asc())
        .get()
        .await
        .map_err(|error| error.to_string())?;
    let desired = powerdns_rrsets(zone_name, &records);
    let managed = managed_rrset_keys(zone);
    let mut rrsets = desired.clone();
    rrsets.extend(powerdns_deletes(zone_name, &existing, &desired, &managed));

    let payload = json!({ "rrsets": rrsets }).to_string();
    let response = ureq::patch(&url)
        .header("X-API-Key", &api_key)
        .header("Content-Type", "application/json")
        .send(payload.as_str())
        .map_err(|error| format!("PowerDNS request failed: {error}"))?;
    if !response.status().is_success() {
        return Err(format!("PowerDNS returned status {}.", response.status()));
    }

    let snapshot = managed_rrsets_json(&desired);
    update!(zone { managed_rrsets: Some(snapshot.as_str()) })
        .await
        .map_err(|error| error.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record<'a>(name: &'a str, record_type: &'a str, content: &'a str, priority: Option<i32>) -> RecordInput<'a> {
        RecordInput {
            name,
            record_type,
            content,
            ttl: 300,
            priority,
        }
    }

    #[test]
    fn record_validation_and_fqdns_are_safe() {
        assert!(valid_record_name("@"));
        assert!(valid_record_name("www"));
        assert!(valid_record_name("*"));
        assert!(!valid_record_name("../etc"));
        assert!(!valid_record_name("bad name"));
        assert_eq!(fqdn("Example.com.", "@"), "Example.com.");
        assert_eq!(fqdn("example.com", "www"), "www.example.com.");
        assert!(valid_record_type("A"));
        assert!(!valid_record_type("SOA"));
        assert!(valid_ttl(300));
        assert!(!valid_ttl(10));
        assert!(valid_priority(Some(10)));
        assert!(!valid_priority(Some(70000)));
        assert!(valid_endpoint("http://127.0.0.1:8081"));
        assert!(!valid_endpoint("ftp://example.com"));
    }

    #[test]
    fn powerdns_rrsets_group_records_and_normalize_content() {
        let records = vec![
            record("@", "A", "203.0.113.10", None),
            record("www", "A", "203.0.113.10", None),
            record("@", "MX", "mail.example.com", Some(10)),
            record("@", "TXT", "v=spf1 -all", None),
        ];
        let rrsets = powerdns_rrsets_from("example.com", &records);
        assert_eq!(rrsets.len(), 4);
        let mx = rrsets.iter().find(|row| row["type"] == "MX").expect("mx");
        assert_eq!(mx["name"], "example.com.");
        assert_eq!(mx["records"][0]["content"], "10 mail.example.com.");
        let txt = rrsets.iter().find(|row| row["type"] == "TXT").expect("txt");
        assert_eq!(txt["records"][0]["content"], "\"v=spf1 -all\"");
    }

    #[test]
    fn powerdns_deletes_only_managed_removed_rrsets_and_keeps_manual_records() {
        let existing = serde_json::json!({
            "rrsets": [
                {"name": "example.com.", "type": "SOA"},
                {"name": "example.com.", "type": "NS"},
                {"name": "old.example.com.", "type": "A"},
                {"name": "new.example.com.", "type": "A"},
                {"name": "manual.example.com.", "type": "A"}
            ]
        });
        let desired = vec![serde_json::json!({
            "name": "new.example.com.",
            "type": "A"
        })];
        let managed = vec![
            ("old.example.com.".to_owned(), "A".to_owned()),
            ("new.example.com.".to_owned(), "A".to_owned()),
        ];
        let deletes = powerdns_deletes("example.com", &existing, &desired, &managed);
        assert_eq!(deletes.len(), 1);
        assert_eq!(deletes[0]["name"], "old.example.com.");
        assert_eq!(deletes[0]["changetype"], "DELETE");

        // With no managed snapshot yet, nothing is deleted.
        let deletes = powerdns_deletes("example.com", &existing, &desired, &[]);
        assert!(deletes.is_empty());
    }
}
