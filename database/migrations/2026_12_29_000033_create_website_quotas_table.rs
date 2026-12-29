use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("website_quotas", |table| {
            table.id();
            table.foreign_id("website_id").constrained().cascade_on_delete();
            table.integer("max_databases").default(5);
            table.integer("max_processes").default(5);
            table.integer("max_cron_jobs").default(20);
            table.timestamps();

            table.unique(["website_id"]);
        })
        .await
}
