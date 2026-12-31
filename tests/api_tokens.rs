use app::models::{ApiToken, NodeJob, Role, Tenant, User, Website};
use app::support::permissions as catalog;
use laravel::model::create;
use laravel::testing::prelude::*;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn unique_id() -> u64 {
    let n = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64;
    80_000_000 + (t % 1_000_000_000) + n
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

#[laravel::test]
async fn customers_create_scoped_tokens_and_use_the_public_api(app: Application) -> laravel::Result<()> {
    let user = customer().await?;
    let tenant = create!(Tenant {
        parent_id: None,
        name: "API Tenant",
        slug: format!("api-tenant-{}", unique_id()),
        owner_id: Some(user.id),
        status: "active",
    })
    .await?;
    let website = create!(Website {
        tenant_id: tenant.id,
        owner_id: Some(user.id),
        name: "API Site",
        slug: format!("api-site-{}", unique_id()),
        primary_domain: None,
        website_type: "static",
        document_root: "public",
        status: "active",
    })
    .await?;

    app.get("/settings/tokens")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Tokens")
        .has_count("tokens", 0);

    app.post("/settings/tokens")
        .acting_as(&user)
        .form([("name", "deploy"), ("scopes[]", "websites.read")])
        .await
        .assert_redirect_to("/settings/tokens");
    let token = ApiToken::query()
        .filter(ApiToken::user_id.eq(user.id))
        .first_or_fail()
        .await?;
    assert_eq!(token.name, "deploy");
    assert_eq!(token.scopes, "websites.read");
    assert_eq!(token.token_hash.len(), 64);
    assert!(token.last_used_at.is_none());

    // The raw token is only known from the creation step, so issue one through the helper for API calls.
    let (_fresh, raw) = app::support::api_tokens::issue(
        user.id,
        "api-client",
        &["websites.read".to_owned()],
        None,
    )
    .await?;

    app.get("/api/v1/me")
        .header("authorization", format!("Bearer {raw}").as_str())
        .await
        .assert_ok();
    app.get("/api/v1/websites")
        .header("authorization", format!("Bearer {raw}").as_str())
        .await
        .assert_ok();

    app.get("/api/v1/billing")
        .header("authorization", format!("Bearer {raw}").as_str())
        .await
        .assert_forbidden();

    app.get("/api/v1/websites").await.assert_unauthorized();
    app.get("/api/v1/websites")
        .header("authorization", "Bearer vh_invalid_token_value_123456")
        .await
        .assert_unauthorized();

    // Tokens are scoped to the owner and visible in the page.
    app.get("/settings/tokens")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Settings/Tokens")
        .has_count("tokens", 2);

    app.post(format!("/settings/tokens/{}/revoke", token.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/settings/tokens");
    let revoked = ApiToken::query()
        .filter(ApiToken::id.eq(token.id))
        .first_or_fail()
        .await?;
    assert!(revoked.revoked_at.is_some());

    let _ = website;
    Ok(())
}

#[laravel::test]
async fn expired_leases_return_running_jobs_to_the_queue(app: Application) -> laravel::Result<()> {
    let agent = enrolled_agent(&app, "node-lease").await?;
    let node = app::models::Node::query()
        .filter(app::models::Node::name.eq("node-lease"))
        .first_or_fail()
        .await?;
    let stale = create!(NodeJob {
        node_id: node.id,
        kind: "noop.ping",
        payload: Some("{}".to_owned()),
        output: None,
        error: None,
        idempotency_key: Some(format!("lease-{}", unique_id())),
        signature: None,
        status: "running",
        attempts: 1,
        max_attempts: 3,
        available_at: Some(laravel::now() - laravel::time::ToSpan::minutes(5)),
        completed_at: None,
        .. 
    })
    .await?;

    app.post("/api/node/jobs/claim")
        .json(signed_claim_request(&agent))
        .await
        .assert_ok();

    let reclaimed = NodeJob::query()
        .filter(NodeJob::id.eq(stale.id))
        .first_or_fail()
        .await?;
    assert_eq!(reclaimed.status, "running");
    assert_eq!(reclaimed.attempts, 2);
    assert!(reclaimed.available_at.is_some());

    Ok(())
}

struct TestAgent {
    node: String,
    seed: String,
}

fn signed_claim_request(agent: &TestAgent) -> serde_json::Value {
    let timestamp = veehost_protocol::unix_now();
    let nonce = veehost_protocol::random_hex(16);
    let message = veehost_protocol::claim_signing_input(&agent.node, timestamp, &nonce, "1.0.0");
    let signature = veehost_protocol::sign_base64(&agent.seed, &message).unwrap();
    serde_json::json!({
        "node": agent.node,
        "timestamp": timestamp,
        "nonce": nonce,
        "agent_version": "1.0.0",
        "signature": signature,
    })
}

async fn enrolled_agent(app: &Application, name: &str) -> laravel::Result<TestAgent> {
    let token = format!("token-{name}");
    let node = create!(app::models::Node {
        name,
        hostname: None,
        ip_address: None,
        status: "pending",
        last_seen_at: None,
    })
    .await?;
    let hash = laravel::hash::make(&token).await?;
    create!(app::models::NodeCredential {
        node_id: node.id,
        kind: "bootstrap_token",
        name: Some("Bootstrap token".to_owned()),
        secret_hash: Some(hash.as_str().to_owned()),
        public_key: None,
        fingerprint: None,
        status: "active",
        expires_at: None,
        revoked_at: None,
        last_used_at: None,
    })
    .await?;
    let (seed, public_key) = veehost_protocol::generate_keypair().unwrap();
    app.post("/api/node/enroll")
        .json(serde_json::json!({
            "node": name,
            "token": token,
            "public_key": public_key,
            "agent_version": "1.0.0",
        }))
        .await
        .assert_ok();
    Ok(TestAgent {
        node: name.to_owned(),
        seed,
    })
}

#[laravel::test]
async fn super_admin_role_has_every_permission(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let role = Role::query()
        .filter(Role::name.eq(catalog::SUPER_ADMIN_ROLE))
        .first_or_fail()
        .await?;
    let permissions = role.permissions().get().await?;
    assert_eq!(permissions.len(), catalog::CATALOG.len());
    assert!(role.is_system);
    Ok(())
}
