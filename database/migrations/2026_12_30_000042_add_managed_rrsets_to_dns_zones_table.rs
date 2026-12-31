use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("dns_zones", |table| {
            table.text("managed_rrsets").nullable();
        })
        .await
}
