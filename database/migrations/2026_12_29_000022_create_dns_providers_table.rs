use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("dns_providers", |table| {
            table.id();
            table.string("name");
            table.string("driver").length(40);
            table.string("status").length(20).default("active");
            table.timestamps();
        })
        .await
}
