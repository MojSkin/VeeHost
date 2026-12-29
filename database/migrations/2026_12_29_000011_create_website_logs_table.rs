use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("website_logs", |table| {
            table.id();
            table.foreign_id("website_id").constrained().cascade_on_delete();
            table.string("level").length(10).default("info");
            table.string("source").length(60).nullable();
            table.text("message");
            table.timestamp("created_at").nullable().index();
        })
        .await
}
