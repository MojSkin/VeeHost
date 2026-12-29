use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("dns_sync_logs", |table| {
            table.id();
            table.foreign_id("dns_zone_id").constrained().cascade_on_delete();
            table.string("status").length(20).default("pending");
            table.text("message").nullable();
            table.timestamp("synced_at").nullable();
            table.timestamps();
        })
        .await
}
