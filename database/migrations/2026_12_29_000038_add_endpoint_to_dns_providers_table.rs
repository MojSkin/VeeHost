use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("dns_providers", |table| {
            table.string("endpoint").length(500).nullable();
        })
        .await
}
