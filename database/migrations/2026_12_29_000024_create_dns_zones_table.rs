use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("dns_zones", |table| {
            table.id();
            table.foreign_id("domain_id").constrained().cascade_on_delete();
            table
                .foreign_id("dns_provider_id")
                .nullable()
                .references("dns_providers")
                .null_on_delete();
            table.string("name").length(253).index();
            table.string("status").length(20).default("pending").index();
            table.timestamps();

            table.unique(["domain_id"]);
        })
        .await
}
