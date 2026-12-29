use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("database_backup_schedules", |table| {
            table.id();
            table.foreign_id("database_id").constrained().cascade_on_delete();
            table.string("frequency").length(20).default("daily");
            table.integer("retention").default(7);
            table.boolean("enabled").default(true);
            table.timestamp("next_run_at").nullable();
            table.timestamp("last_run_at").nullable();
            table.timestamps();
        })
        .await
}