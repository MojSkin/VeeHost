use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("domains", |table| {
            table.id();
            table.foreign_id("website_id").constrained().cascade_on_delete();
            table.foreign_id("tenant_id").constrained().cascade_on_delete();
            table.string("name").unique();
            table.string("kind").length(20).default("primary");
            table.string("status").length(20).default("active");
            table.boolean("ssl_enabled").default(false);
            table.timestamps();
        })
        .await
}
