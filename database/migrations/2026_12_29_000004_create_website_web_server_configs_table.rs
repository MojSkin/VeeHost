use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("website_web_server_configs", |table| {
            table.id();
            table.foreign_id("website_id").constrained().cascade_on_delete();
            table.string("engine").length(20).index();
            table.integer("version").default(1);
            table.string("status").length(20).default("pending");
            table.text("config");
            table.string("checksum").length(64).nullable();
            table.timestamp("applied_at").nullable();
            table.timestamps();
        })
        .await
}
