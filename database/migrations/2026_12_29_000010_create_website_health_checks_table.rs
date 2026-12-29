use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("website_health_checks", |table| {
            table.id();
            table.foreign_id("website_id").constrained().cascade_on_delete();
            table.string("url").length(500);
            table.integer("status_code").nullable();
            table.boolean("ok").default(false);
            table.integer("response_ms").nullable();
            table.text("message").nullable();
            table.timestamp("checked_at").index();
            table.timestamps();
        })
        .await
}
