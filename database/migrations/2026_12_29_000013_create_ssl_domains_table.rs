use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("ssl_domains", |table| {
            table.id();
            table.foreign_id("ssl_certificate_id").constrained().cascade_on_delete();
            table.foreign_id("domain_id").constrained().cascade_on_delete();
            table.timestamps();

            table.unique(["ssl_certificate_id", "domain_id"]);
        })
        .await
}
