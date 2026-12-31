use app::models::{DnsCredential, DnsProvider, Role, User};
use app::support::permissions as catalog;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn admin() -> laravel::Result<User> {
    let user = User::factory().create().await?;
    let role = Role::query()
        .filter(Role::name.eq(catalog::ADMIN_ROLE))
        .first_or_fail()
        .await?;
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

fn unique() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64
}

#[laravel::test]
async fn admins_update_provider_and_rotate_its_api_key(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let customer = customer().await?;
    let value = unique();

    app.post("/admin/dns/providers")
        .acting_as(&admin)
        .form([
            ("name", "Editable PowerDNS"),
            ("driver", "powerdns"),
            ("endpoint", "http://127.0.0.1:8081"),
            ("api_key", "initial-secret"),
        ])
        .await
        .assert_redirect_to("/admin/dns");

    let provider = DnsProvider::query()
        .filter(DnsProvider::name.eq("Editable PowerDNS"))
        .first_or_fail()
        .await?;
    let original_credential = DnsCredential::query()
        .filter(DnsCredential::dns_provider_id.eq(provider.id))
        .first_or_fail()
        .await?;

    // Customers cannot update providers or rotate keys.
    app.post(format!("/admin/dns/providers/{}/update", provider.id))
        .acting_as(&customer)
        .form([
            ("name", "Hacked"),
            ("driver", "powerdns"),
            ("endpoint", "http://127.0.0.1:9999"),
        ])
        .await
        .assert_forbidden();
    app.post(format!("/admin/dns/providers/{}/rotate-key", provider.id))
        .acting_as(&customer)
        .form([("api_key", "hacked")])
        .await
        .assert_forbidden();

    // Validation rejects a bad endpoint and driver.
    app.post(format!("/admin/dns/providers/{}/update", provider.id))
        .acting_as(&admin)
        .from("/admin/dns")
        .form([
            ("name", "Editable PowerDNS"),
            ("driver", "powerdns"),
            ("endpoint", "ftp://example.com"),
        ])
        .await
        .assert_redirect_back_with_errors(&["endpoint"]);
    app.post(format!("/admin/dns/providers/{}/update", provider.id))
        .acting_as(&admin)
        .from("/admin/dns")
        .form([
            ("name", "Editable PowerDNS"),
            ("driver", "cloudflare"),
            ("endpoint", "http://127.0.0.1:8082"),
        ])
        .await
        .assert_redirect_back_with_errors(&["driver"]);

    // Update the provider without a new key: key must stay the same.
    app.post(format!("/admin/dns/providers/{}/update", provider.id))
        .acting_as(&admin)
        .form([
            ("name", "Renamed PowerDNS"),
            ("driver", "powerdns"),
            ("endpoint", "http://127.0.0.1:8082"),
            ("api_key", ""),
        ])
        .await
        .assert_redirect_to("/admin/dns");

    let updated = DnsProvider::query()
        .filter(DnsProvider::id.eq(provider.id))
        .first_or_fail()
        .await?;
    assert_eq!(updated.name, "Renamed PowerDNS");
    assert_eq!(updated.driver, "powerdns");
    assert_eq!(updated.endpoint.as_deref(), Some("http://127.0.0.1:8082"));

    let credential_before_rotate = DnsCredential::query()
        .filter(DnsCredential::id.eq(original_credential.id))
        .first_or_fail()
        .await?;
    assert_eq!(
        laravel::crypt::decrypt_string(
            credential_before_rotate
                .secret_encrypted
                .as_deref()
                .expect("secret")
        )?,
        "initial-secret"
    );

    // Rotating with an empty key fails validation.
    app.post(format!("/admin/dns/providers/{}/rotate-key", provider.id))
        .acting_as(&admin)
        .from("/admin/dns")
        .form([("api_key", "   ")])
        .await
        .assert_redirect_back_with_errors(&["api_key"]);

    // Rotate the key: the stored credential is replaced and stays encrypted.
    app.post(format!("/admin/dns/providers/{}/rotate-key", provider.id))
        .acting_as(&admin)
        .form([("api_key", "rotated-secret")])
        .await
        .assert_redirect_to("/admin/dns");

    let credentials = DnsCredential::query()
        .filter(DnsCredential::dns_provider_id.eq(provider.id))
        .get()
        .await?;
    assert_eq!(credentials.len(), 1);
    assert_eq!(credentials[0].id, original_credential.id);
    let secret = credentials[0].secret_encrypted.as_deref().expect("secret");
    assert_ne!(secret, "rotated-secret");
    assert_eq!(laravel::crypt::decrypt_string(secret)?, "rotated-secret");

    // Editing the provider with a new key also rotates it.
    app.post(format!("/admin/dns/providers/{}/update", provider.id))
        .acting_as(&admin)
        .form([
            ("name", "Renamed PowerDNS"),
            ("driver", "powerdns"),
            ("endpoint", "http://127.0.0.1:8083"),
            ("api_key", "edit-rotated-secret"),
        ])
        .await
        .assert_redirect_to("/admin/dns");

    let page = app.get("/admin/dns").acting_as(&admin).await.assert_inertia();
    assert_eq!(page.prop("providers.0.name").and_then(|value| value.as_str()), Some("Renamed PowerDNS"));
    assert_eq!(
        page.prop("providers.0.endpoint").and_then(|value| value.as_str()),
        Some("http://127.0.0.1:8083")
    );
    assert_eq!(page.prop("providers.0.has_api_key").and_then(|value| value.as_bool()), Some(true));

    let credential_after_edit = DnsCredential::query()
        .filter(DnsCredential::id.eq(original_credential.id))
        .first_or_fail()
        .await?;
    assert_eq!(
        laravel::crypt::decrypt_string(
            credential_after_edit
                .secret_encrypted
                .as_deref()
                .expect("secret")
        )?,
        "edit-rotated-secret"
    );

    // Unknown providers return 404.
    let missing = 999_000_000 + value % 1_000;
    app.post(format!("/admin/dns/providers/{missing}/update"))
        .acting_as(&admin)
        .form([
            ("name", "Missing"),
            ("driver", "powerdns"),
        ])
        .await
        .assert_not_found();
    app.post(format!("/admin/dns/providers/{missing}/rotate-key"))
        .acting_as(&admin)
        .form([("api_key", "secret")])
        .await
        .assert_not_found();

    // Rotating a key creates a credential when none exists yet.
    let keyless = create!(DnsProvider {
        name: "Keyless PowerDNS",
        driver: "powerdns",
        endpoint: Some("http://127.0.0.1:8084"),
        status: "active",
    })
    .await?;
    app.post(format!("/admin/dns/providers/{}/rotate-key", keyless.id))
        .acting_as(&admin)
        .form([("api_key", "fresh-secret")])
        .await
        .assert_redirect_to("/admin/dns");
    let keyless_credential = DnsCredential::query()
        .filter(DnsCredential::dns_provider_id.eq(keyless.id))
        .first_or_fail()
        .await?;
    assert_eq!(
        laravel::crypt::decrypt_string(
            keyless_credential
                .secret_encrypted
                .as_deref()
                .expect("secret")
        )?,
        "fresh-secret"
    );

    Ok(())
}
