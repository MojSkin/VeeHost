use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("database_backups", |table| {
            table.id();
            table.foreign_id("database_id").constrained().cascade_on_delete();
            table
                .foreign_id("node_id")
                .nullable()
                .references("nodes")
                .null_on_delete();
            table.string("file_path").length(500);
            table.big_integer("size_bytes").nullable();
            table.string("status").length(20).default("pending").index();
            table.timestamp("started_at").nullable();
            table.timestamp("finished_at").nullable();
            table.timestamps();
        })
        .await
}
