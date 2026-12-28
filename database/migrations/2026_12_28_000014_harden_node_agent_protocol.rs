use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("node_credentials", |table| {
            table.id();
            table.foreign_id("node_id").constrained().cascade_on_delete();
            table.string("kind").length(30).index();
            table.string("name").nullable();
            table.text("secret_hash").nullable();
            table.text("public_key").nullable();
            table.string("fingerprint").length(64).nullable().index();
            table.string("status").length(20).default("active").index();
            table.timestamp("expires_at").nullable();
            table.timestamp("revoked_at").nullable();
            table.timestamp("last_used_at").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("node_heartbeats", |table| {
            table.id();
            table.foreign_id("node_id").constrained().cascade_on_delete();
            table.string("agent_version").length(32);
            table.integer("protocol_version");
            table.string("status").length(20).default("online");
            table.text("metadata").nullable();
            table.timestamp("received_at").index();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("node_job_logs", |table| {
            table.id();
            table.foreign_id("node_job_id").constrained().cascade_on_delete();
            table.string("level").length(10);
            table.text("message");
            table.timestamp("created_at").nullable();
        })
        .await?;

    tx.schema()
        .alter("node_jobs", |table| {
            table.string("idempotency_key").length(64).nullable().unique();
            table.text("signature").nullable();
            table.text("error").nullable();
            table.integer("max_attempts").default(3);
        })
        .await?;

    tx.schema()
        .alter("nodes", |table| {
            table.drop_column("token_hash");
        })
        .await
}
