use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("database_connections", |table| {
            table.id();
            table.foreign_id("database_id").constrained().cascade_on_delete();
            table
                .foreign_id("node_id")
                .nullable()
                .references("nodes")
                .null_on_delete();
            table.string("host").length(255).nullable();
            table.integer("port").nullable();
            table.string("status").length(20).default("active");
            table.timestamps();
        })
        .await
}
