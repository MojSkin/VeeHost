use app::models::{
    Database, DatabasePermission, DatabaseUser, Node, NodeCredential, NodeJob, Role, Tenant, User, Website,
};
use app::support::permissions as catalog;
use laravel::hash;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use veehost_protocol::{
    ClaimRequest, CompleteJobRequest, EnrollRequest, JobLogEntry, claim_signing_input, complete_signing_input,
    generate_keypair, random_hex, sign_base64, unix_now,
};

const AGENT_VERSION: &str = "1.0.0";

fn nonce() -> String {
    random_hex(16)
}

struct Agent {
    node: String,
    seed: String,
}

async fn register(name: &str, token: &str) -> laravel::Result<Node> {
    let node = create!(Node {
        name,
        hostname: None,
        ip_address: None,
        status: "pending",
        last_seen_at: None,
    })
    .await?;

    let token_hash = hash::make(token).await?;
    create!(NodeCredential {
        node_id: node.id,
        kind: "bootstrap_token",
        name: Some("Bootstrap token".to_owned()),
        secret_hash: Some(token_hash.as_str().to_owned()),
        public_key: None,
        fingerprint: None,
        status: "active",
        expires_at: None,
        revoked_at: None,
        last_used_at: None,
    })
    .await?;

    Ok(node)
}

async fn enrolled(app: &Application, node_name: &str, token: &str) -> laravel::Result<(Agent, Node)> {
    let node = register(node_name, token).await?;
    let (seed, public_key) = generate_keypair().expect("keypair");

    app.post("/api/node/enroll")
        .json(json!(EnrollRequest {
            node: node_name.to_owned(),
            token: token.to_owned(),
            public_key,
            agent_version: AGENT_VERSION.to_owned(),
        }))
        .await
        .assert_ok();

    Ok((
        Agent {
            node: node_name.to_owned(),
            seed,
        },
        node,
    ))
}

fn signed_claim(agent: &Agent) -> Value {
    let timestamp = unix_now();
    let nonce = nonce();
    let message = claim_signing_input(&agent.node, timestamp, &nonce, AGENT_VERSION);
    let signature = sign_base64(&agent.seed, &message).expect("signature");

    json!(ClaimRequest {
        node: agent.node.clone(),
        timestamp,
        nonce,
        agent_version: AGENT_VERSION.to_owned(),
        signature,
    })
}

fn signed_complete(agent: &Agent, job_id: u64, idempotency_key: &str, status: &str, error: Option<&str>) -> Value {
    let timestamp = unix_now();
    let nonce = nonce();
    let output = (status == "completed").then(|| "{}".to_owned());
    let error = error.map(str::to_owned);
    let logs = vec![JobLogEntry {
        level: "info".to_owned(),
        message: "job handled".to_owned(),
    }];
    let message = complete_signing_input(
        &agent.node,
        timestamp,
        &nonce,
        AGENT_VERSION,
        job_id,
        idempotency_key,
        status,
        &output,
        &error,
        &logs,
    );
    let signature = sign_base64(&agent.seed, &message).expect("signature");

    json!(CompleteJobRequest {
        node: agent.node.clone(),
        timestamp,
        nonce,
        agent_version: AGENT_VERSION.to_owned(),
        signature,
        job_id,
        idempotency_key: idempotency_key.to_owned(),
        status: status.to_owned(),
        output,
        error,
        logs,
    })
}

async fn claim_and_complete(
    app: &Application,
    agent: &Agent,
    job_id: u64,
    status: &str,
    error: Option<&str>,
) -> laravel::Result<()> {
    app.post("/api/node/jobs/claim")
        .json(signed_claim(agent))
        .await
        .assert_ok();

    let job = NodeJob::query().filter(NodeJob::id.eq(job_id)).first_or_fail().await?;
    assert_eq!(job.status, "running");
    let key = job.idempotency_key.clone().expect("idempotency key");

    app.post("/api/node/jobs/complete")
        .json(signed_complete(agent, job.id, &key, status, error))
        .await
        .assert_ok();

    Ok(())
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

async fn site(user: &User, node: &Node, suffix: &str) -> laravel::Result<Website> {
    let tenant = create!(Tenant {
        parent_id: None,
        name: format!("Database Jobs Tenant {suffix}"),
        slug: format!("database-jobs-tenant-{suffix}"),
        owner_id: Some(user.id),
        status: "active",
    })
    .await?;

    create!(Website {
        tenant_id: tenant.id,
        owner_id: Some(user.id),
        node_id: Some(node.id),
        name: format!("Database Jobs Site {suffix}"),
        slug: format!("database-jobs-site-{suffix}"),
        primary_domain: Some(format!("database-jobs-{suffix}.example.com")),
        website_type: "laravel",
        document_root: "public",
        status: "active",
    })
    .await
}

#[laravel::test]
async fn database_and_user_jobs_mark_records_active_when_completed(app: Application) -> laravel::Result<()> {
    let (agent, node) = enrolled(&app, "database-jobs-node", "database-jobs-token").await?;
    let user = customer().await?;
    let website = site(&user, &node, "success").await?;

    app.post(format!("/websites/{}/databases", website.id))
        .acting_as(&user)
        .form([("name", "app"), ("engine", "postgresql")])
        .await
        .assert_redirect_to("/databases");
    let database = Database::query()
        .filter(Database::website_id.eq(website.id) & Database::name.eq("app"))
        .first_or_fail()
        .await?;
    assert_eq!(database.status, "pending");
    let job = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id) & NodeJob::kind.eq("database.create"))
        .first_or_fail()
        .await?;
    claim_and_complete(&app, &agent, job.id, "completed", None).await?;

    let database = Database::query()
        .filter(Database::id.eq(database.id))
        .first_or_fail()
        .await?;
    assert_eq!(database.status, "active");

    app.post(format!("/databases/{}/users", database.id))
        .acting_as(&user)
        .form([("username", "app_user"), ("password", "s3cret!pass")])
        .await
        .assert_redirect_to("/databases");
    let database_user = DatabaseUser::query()
        .filter(DatabaseUser::database_id.eq(database.id))
        .first_or_fail()
        .await?;
    assert_eq!(database_user.status, "pending");
    let job = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id) & NodeJob::kind.eq("database_user.create"))
        .first_or_fail()
        .await?;
    claim_and_complete(&app, &agent, job.id, "completed", None).await?;

    let database_user = DatabaseUser::query()
        .filter(DatabaseUser::id.eq(database_user.id))
        .first_or_fail()
        .await?;
    assert_eq!(database_user.status, "active");

    app.post(format!("/database-users/{}/rotate-password", database_user.id))
        .acting_as(&user)
        .form([("password", "N3w-secret!pass")])
        .await
        .assert_redirect_to("/databases")
        .assert_session_has("status", "Password rotation for database user app_user was queued.");
    let rotating = DatabaseUser::query()
        .filter(DatabaseUser::id.eq(database_user.id))
        .first_or_fail()
        .await?;
    assert_eq!(rotating.status, "pending");
    let encrypted = rotating.password_encrypted.clone().expect("encrypted password");
    assert_eq!(laravel::crypt::decrypt_string(&encrypted)?, "N3w-secret!pass");
    let rotation_job = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id) & NodeJob::kind.eq("database_user.rotate_password"))
        .first_or_fail()
        .await?;
    let payload: Value = serde_json::from_str(rotation_job.payload.as_deref().unwrap_or("{}"))?;
    assert_eq!(payload["database_user_id"].as_u64(), Some(database_user.id));
    assert_eq!(payload["username"].as_str(), Some("app_user"));
    assert_eq!(payload["password"].as_str(), Some("N3w-secret!pass"));
    claim_and_complete(&app, &agent, rotation_job.id, "completed", None).await?;
    let rotated = DatabaseUser::query()
        .filter(DatabaseUser::id.eq(database_user.id))
        .first_or_fail()
        .await?;
    assert_eq!(rotated.status, "active");

    let database_user_id = database_user.id.to_string();
    app.post(format!("/databases/{}/grants", database.id))
        .acting_as(&user)
        .form([("database_user_id", database_user_id.as_str()), ("privilege", "read")])
        .await
        .assert_redirect_to("/databases");
    let job = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id) & NodeJob::kind.eq("database_grant.add"))
        .first_or_fail()
        .await?;
    claim_and_complete(&app, &agent, job.id, "completed", None).await?;
    assert_eq!(
        DatabasePermission::query()
            .filter(DatabasePermission::database_id.eq(database.id))
            .count()
            .await?,
        1
    );

    let permission = DatabasePermission::query()
        .filter(DatabasePermission::database_id.eq(database.id))
        .first_or_fail()
        .await?;
    app.post(format!("/database-permissions/{}/delete", permission.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/databases");
    let job = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id) & NodeJob::kind.eq("database_grant.revoke"))
        .first_or_fail()
        .await?;
    claim_and_complete(&app, &agent, job.id, "completed", None).await?;
    assert_eq!(
        DatabasePermission::query()
            .filter(DatabasePermission::database_id.eq(database.id))
            .count()
            .await?,
        0
    );

    app.post(format!("/websites/{}/databases", website.id))
        .acting_as(&user)
        .form([("name", "local"), ("engine", "sqlite")])
        .await
        .assert_redirect_to("/databases");
    let local = Database::query()
        .filter(Database::website_id.eq(website.id) & Database::name.eq("local"))
        .first_or_fail()
        .await?;
    assert_eq!(local.status, "pending");
    let job = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id) & NodeJob::kind.eq("database_sqlite.create"))
        .first_or_fail()
        .await?;
    claim_and_complete(&app, &agent, job.id, "completed", None).await?;
    let local = Database::query()
        .filter(Database::id.eq(local.id))
        .first_or_fail()
        .await?;
    assert_eq!(local.status, "active");

    Ok(())
}

#[laravel::test]
async fn database_and_user_jobs_retry_then_mark_records_failed(app: Application) -> laravel::Result<()> {
    let (agent, node) = enrolled(&app, "database-fail-node", "database-fail-token").await?;
    let user = customer().await?;
    let website = site(&user, &node, "failure").await?;

    app.post(format!("/websites/{}/databases", website.id))
        .acting_as(&user)
        .form([("name", "broken"), ("engine", "mysql")])
        .await
        .assert_redirect_to("/databases");
    let database = Database::query()
        .filter(Database::website_id.eq(website.id) & Database::name.eq("broken"))
        .first_or_fail()
        .await?;
    let mut job = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id) & NodeJob::kind.eq("database.create"))
        .first_or_fail()
        .await?;
    update!(job { max_attempts: 1 }).await?;

    claim_and_complete(&app, &agent, job.id, "failed", Some("database failed")).await?;
    let failed_job = NodeJob::query().filter(NodeJob::id.eq(job.id)).first_or_fail().await?;
    assert_eq!(failed_job.status, "failed");
    let database = Database::query()
        .filter(Database::id.eq(database.id))
        .first_or_fail()
        .await?;
    assert_eq!(database.status, "failed");

    // A successful database lets the user flow run, then the user job fails after its final attempt.
    app.post(format!("/websites/{}/databases", website.id))
        .acting_as(&user)
        .form([("name", "working"), ("engine", "postgresql")])
        .await
        .assert_redirect_to("/databases");
    let working = Database::query()
        .filter(Database::website_id.eq(website.id) & Database::name.eq("working"))
        .first_or_fail()
        .await?;
    let create_job = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id) & NodeJob::kind.eq("database.create"))
        .order_by(NodeJob::id.desc())
        .first_or_fail()
        .await?;
    claim_and_complete(&app, &agent, create_job.id, "completed", None).await?;
    let working = Database::query()
        .filter(Database::id.eq(working.id))
        .first_or_fail()
        .await?;
    assert_eq!(working.status, "active");

    app.post(format!("/databases/{}/users", working.id))
        .acting_as(&user)
        .form([("username", "working_user"), ("password", "s3cret!pass")])
        .await
        .assert_redirect_to("/databases");
    let database_user = DatabaseUser::query()
        .filter(DatabaseUser::database_id.eq(working.id))
        .first_or_fail()
        .await?;
    assert_eq!(database_user.status, "pending");
    let mut user_job = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id) & NodeJob::kind.eq("database_user.create"))
        .first_or_fail()
        .await?;
    update!(user_job { max_attempts: 2 }).await?;

    claim_and_complete(&app, &agent, user_job.id, "failed", Some("first user error")).await?;
    let retried_job = NodeJob::query()
        .filter(NodeJob::id.eq(user_job.id))
        .first_or_fail()
        .await?;
    assert_eq!(retried_job.status, "pending");
    let after_retry = DatabaseUser::query()
        .filter(DatabaseUser::id.eq(database_user.id))
        .first_or_fail()
        .await?;
    assert_eq!(after_retry.status, "pending");

    claim_and_complete(&app, &agent, user_job.id, "failed", Some("second user error")).await?;
    let failed_job = NodeJob::query()
        .filter(NodeJob::id.eq(user_job.id))
        .first_or_fail()
        .await?;
    assert_eq!(failed_job.status, "failed");
    let failed_user = DatabaseUser::query()
        .filter(DatabaseUser::id.eq(database_user.id))
        .first_or_fail()
        .await?;
    assert_eq!(failed_user.status, "failed");

    app.post(format!("/database-users/{}/rotate-password", database_user.id))
        .acting_as(&user)
        .form([("password", "N3w-failing-pass")])
        .await
        .assert_redirect_to("/databases");
    let rotating = DatabaseUser::query()
        .filter(DatabaseUser::id.eq(database_user.id))
        .first_or_fail()
        .await?;
    assert_eq!(rotating.status, "pending");
    let mut rotation_job = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id) & NodeJob::kind.eq("database_user.rotate_password"))
        .first_or_fail()
        .await?;
    update!(rotation_job { max_attempts: 1 }).await?;
    claim_and_complete(&app, &agent, rotation_job.id, "failed", Some("rotation failed")).await?;
    let failed_rotation = NodeJob::query()
        .filter(NodeJob::id.eq(rotation_job.id))
        .first_or_fail()
        .await?;
    assert_eq!(failed_rotation.status, "failed");
    let failed_user = DatabaseUser::query()
        .filter(DatabaseUser::id.eq(database_user.id))
        .first_or_fail()
        .await?;
    assert_eq!(failed_user.status, "failed");

    Ok(())
}

#[laravel::test]
async fn mariadb_database_and_user_jobs_mark_records_active_when_completed(app: Application) -> laravel::Result<()> {
    let (agent, node) = enrolled(&app, "mariadb-jobs-node", "mariadb-jobs-token").await?;
    let user = customer().await?;
    let website = site(&user, &node, "mariadb").await?;

    app.post(format!("/websites/{}/databases", website.id))
        .acting_as(&user)
        .form([("name", "shop"), ("engine", "mariadb")])
        .await
        .assert_redirect_to("/databases");
    let database = Database::query()
        .filter(Database::website_id.eq(website.id) & Database::name.eq("shop"))
        .first_or_fail()
        .await?;
    assert_eq!(database.engine, "mariadb");
    assert_eq!(database.status, "pending");
    let job = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id) & NodeJob::kind.eq("database.create"))
        .first_or_fail()
        .await?;
    let payload: Value = serde_json::from_str(job.payload.as_deref().unwrap_or("{}"))?;
    assert_eq!(payload["engine"].as_str(), Some("mariadb"));
    claim_and_complete(&app, &agent, job.id, "completed", None).await?;
    let database = Database::query()
        .filter(Database::id.eq(database.id))
        .first_or_fail()
        .await?;
    assert_eq!(database.status, "active");

    app.post(format!("/databases/{}/users", database.id))
        .acting_as(&user)
        .form([("username", "shop_user"), ("password", "s3cret!pass")])
        .await
        .assert_redirect_to("/databases");
    let database_user = DatabaseUser::query()
        .filter(DatabaseUser::database_id.eq(database.id))
        .first_or_fail()
        .await?;
    assert_eq!(database_user.status, "pending");
    let job = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id) & NodeJob::kind.eq("database_user.create"))
        .first_or_fail()
        .await?;
    let payload: Value = serde_json::from_str(job.payload.as_deref().unwrap_or("{}"))?;
    assert_eq!(payload["engine"].as_str(), Some("mariadb"));
    claim_and_complete(&app, &agent, job.id, "completed", None).await?;
    let database_user = DatabaseUser::query()
        .filter(DatabaseUser::id.eq(database_user.id))
        .first_or_fail()
        .await?;
    assert_eq!(database_user.status, "active");

    app.post(format!("/database-users/{}/rotate-password", database_user.id))
        .acting_as(&user)
        .form([("password", "N3w-secret!pass")])
        .await
        .assert_redirect_to("/databases");
    let rotating = DatabaseUser::query()
        .filter(DatabaseUser::id.eq(database_user.id))
        .first_or_fail()
        .await?;
    assert_eq!(rotating.status, "pending");
    let rotation_job = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id) & NodeJob::kind.eq("database_user.rotate_password"))
        .first_or_fail()
        .await?;
    let payload: Value = serde_json::from_str(rotation_job.payload.as_deref().unwrap_or("{}"))?;
    assert_eq!(payload["engine"].as_str(), Some("mariadb"));
    claim_and_complete(&app, &agent, rotation_job.id, "completed", None).await?;
    let rotated = DatabaseUser::query()
        .filter(DatabaseUser::id.eq(database_user.id))
        .first_or_fail()
        .await?;
    assert_eq!(rotated.status, "active");

    let database_user_id = database_user.id.to_string();
    app.post(format!("/databases/{}/grants", database.id))
        .acting_as(&user)
        .form([("database_user_id", database_user_id.as_str()), ("privilege", "read")])
        .await
        .assert_redirect_to("/databases");
    let permission = DatabasePermission::query()
        .filter(DatabasePermission::database_id.eq(database.id))
        .first_or_fail()
        .await?;
    let grant_job = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id) & NodeJob::kind.eq("database_grant.add"))
        .first_or_fail()
        .await?;
    let payload: Value = serde_json::from_str(grant_job.payload.as_deref().unwrap_or("{}"))?;
    assert_eq!(payload["engine"].as_str(), Some("mariadb"));
    claim_and_complete(&app, &agent, grant_job.id, "completed", None).await?;
    assert_eq!(
        DatabasePermission::query()
            .filter(DatabasePermission::database_id.eq(database.id))
            .count()
            .await?,
        1
    );

    app.post(format!("/database-permissions/{}/delete", permission.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/databases");
    let revoke_job = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id) & NodeJob::kind.eq("database_grant.revoke"))
        .first_or_fail()
        .await?;
    claim_and_complete(&app, &agent, revoke_job.id, "completed", None).await?;
    assert_eq!(
        DatabasePermission::query()
            .filter(DatabasePermission::database_id.eq(database.id))
            .count()
            .await?,
        0
    );

    app.post(format!("/database-users/{}/delete", database_user.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/databases");
    let delete_user_job = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id) & NodeJob::kind.eq("database_user.delete"))
        .first_or_fail()
        .await?;
    let payload: Value = serde_json::from_str(delete_user_job.payload.as_deref().unwrap_or("{}"))?;
    assert_eq!(payload["engine"].as_str(), Some("mariadb"));
    claim_and_complete(&app, &agent, delete_user_job.id, "completed", None).await?;
    assert_eq!(
        DatabaseUser::query()
            .filter(DatabaseUser::database_id.eq(database.id))
            .count()
            .await?,
        0
    );

    app.post(format!("/databases/{}/delete", database.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/databases");
    let delete_database_job = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id) & NodeJob::kind.eq("database.delete"))
        .first_or_fail()
        .await?;
    let payload: Value = serde_json::from_str(delete_database_job.payload.as_deref().unwrap_or("{}"))?;
    assert_eq!(payload["engine"].as_str(), Some("mariadb"));
    claim_and_complete(&app, &agent, delete_database_job.id, "completed", None).await?;
    assert_eq!(Database::query().filter(Database::id.eq(database.id)).count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn failed_password_rotation_can_be_retried_safely(app: Application) -> laravel::Result<()> {
    let (agent, node) = enrolled(&app, "rotation-retry-node", "rotation-retry-token").await?;
    let user = customer().await?;
    let website = site(&user, &node, "retry").await?;

    app.post(format!("/websites/{}/databases", website.id))
        .acting_as(&user)
        .form([("name", "app"), ("engine", "postgresql")])
        .await
        .assert_redirect_to("/databases");
    let database = Database::query()
        .filter(Database::website_id.eq(website.id) & Database::name.eq("app"))
        .first_or_fail()
        .await?;
    let create_job = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id) & NodeJob::kind.eq("database.create"))
        .first_or_fail()
        .await?;
    claim_and_complete(&app, &agent, create_job.id, "completed", None).await?;

    app.post(format!("/databases/{}/users", database.id))
        .acting_as(&user)
        .form([("username", "app_user"), ("password", "old-secret")])
        .await
        .assert_redirect_to("/databases");
    let database_user = DatabaseUser::query()
        .filter(DatabaseUser::database_id.eq(database.id))
        .first_or_fail()
        .await?;
    let user_job = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id) & NodeJob::kind.eq("database_user.create"))
        .first_or_fail()
        .await?;
    claim_and_complete(&app, &agent, user_job.id, "completed", None).await?;

    let new_secret = "N3w-secret!pass";
    app.post(format!("/database-users/{}/rotate-password", database_user.id))
        .acting_as(&user)
        .form([("password", new_secret)])
        .await
        .assert_redirect_to("/databases");
    let rotating = DatabaseUser::query()
        .filter(DatabaseUser::id.eq(database_user.id))
        .first_or_fail()
        .await?;
    assert_eq!(rotating.status, "pending");
    let encrypted = rotating.password_encrypted.clone().expect("encrypted password");
    assert_eq!(laravel::crypt::decrypt_string(&encrypted)?, new_secret);

    let mut rotation_job = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id) & NodeJob::kind.eq("database_user.rotate_password"))
        .first_or_fail()
        .await?;
    update!(rotation_job { max_attempts: 1 }).await?;
    claim_and_complete(&app, &agent, rotation_job.id, "failed", Some("rotation failed")).await?;

    let failed_user = DatabaseUser::query()
        .filter(DatabaseUser::id.eq(database_user.id))
        .first_or_fail()
        .await?;
    assert_eq!(failed_user.status, "failed");
    assert_eq!(
        laravel::crypt::decrypt_string(&failed_user.password_encrypted.clone().expect("encrypted password"))?,
        new_secret
    );

    app.post(format!("/database-users/{}/retry-password-rotation", database_user.id))
        .acting_as(&user)
        .from("/databases")
        .await
        .assert_redirect_to("/databases")
        .assert_session_has("status", "Password rotation for database user app_user was queued.");

    let retrying = DatabaseUser::query()
        .filter(DatabaseUser::id.eq(database_user.id))
        .first_or_fail()
        .await?;
    assert_eq!(retrying.status, "pending");

    let retry_job = NodeJob::query()
        .filter(NodeJob::node_id.eq(node.id) & NodeJob::kind.eq("database_user.rotate_password"))
        .order_by(NodeJob::id.desc())
        .first_or_fail()
        .await?;
    let payload: Value = serde_json::from_str(retry_job.payload.as_deref().unwrap_or("{}"))?;
    assert_eq!(payload["password"].as_str(), Some(new_secret));
    assert_eq!(payload["username"].as_str(), Some("app_user"));

    claim_and_complete(&app, &agent, retry_job.id, "completed", None).await?;
    let recovered = DatabaseUser::query()
        .filter(DatabaseUser::id.eq(database_user.id))
        .first_or_fail()
        .await?;
    assert_eq!(recovered.status, "active");

    app.post(format!("/database-users/{}/retry-password-rotation", database_user.id))
        .acting_as(&user)
        .from("/databases")
        .await
        .assert_redirect_back_with_errors(&["status"]);

    Ok(())
}
