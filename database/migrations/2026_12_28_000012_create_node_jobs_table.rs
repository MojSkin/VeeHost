use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("node_jobs", |table| {
            table.id();
            table.foreign_id("node_id").constrained().cascade_on_delete();
            table.string("kind").length(100);
            table.text("payload").nullable();
            table.string("status").length(20).default("pending").index();
            table.integer("attempts").default(0);
            table.timestamp("available_at").nullable();
            table.timestamp("completed_at").nullable();
            table.timestamps();
        })
        .await
}
