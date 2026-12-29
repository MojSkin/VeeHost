use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("dns_records", |table| {
            table.id();
            table.foreign_id("dns_zone_id").constrained().cascade_on_delete();
            table.string("name").length(253);
            table.string("type").length(20).index();
            table.text("content");
            table.integer("ttl").default(300);
            table.integer("priority").nullable();
            table.string("status").length(20).default("active");
            table.timestamps();
        })
        .await
}
