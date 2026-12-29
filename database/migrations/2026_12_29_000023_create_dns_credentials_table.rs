use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("dns_credentials", |table| {
            table.id();
            table.foreign_id("dns_provider_id").constrained().cascade_on_delete();
            table.string("name").nullable();
            table.text("secret_encrypted").nullable();
            table.string("status").length(20).default("active");
            table.timestamps();
        })
        .await
}
