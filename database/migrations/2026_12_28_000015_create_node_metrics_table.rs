use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("node_metrics", |table| {
            table.id();
            table.foreign_id("node_id").constrained().cascade_on_delete();
            table.integer("cpu_percent").nullable();
            table.integer("memory_percent").nullable();
            table.integer("disk_percent").nullable();
            table.integer("load_1").nullable();
            table.integer("load_5").nullable();
            table.integer("load_15").nullable();
            table.timestamp("recorded_at").index();
            table.timestamps();
        })
        .await
}
