use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("cron_jobs", |table| {
            table.id();
            table.foreign_id("website_id").constrained().cascade_on_delete();
            table.string("schedule").length(100);
            table.string("command").length(500);
            table.boolean("enabled").default(true);
            table.timestamp("last_run_at").nullable();
            table.string("last_status").length(20).nullable();
            table.timestamps();
        })
        .await
}
