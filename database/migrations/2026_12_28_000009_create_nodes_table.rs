use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("nodes", |table| {
            table.id();
            table.string("name").unique();
            table.string("hostname").nullable();
            table.string("ip_address").length(45).nullable();
            table.string("status").length(20).default("pending").index();
            table.timestamp("last_seen_at").nullable();
            table.timestamps();
        })
        .await
}
