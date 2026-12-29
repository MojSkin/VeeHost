use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("ssl_deployments", |table| {
            table.id();
            table.foreign_id("ssl_certificate_id").constrained().cascade_on_delete();
            table
                .foreign_id("node_id")
                .nullable()
                .references("nodes")
                .null_on_delete();
            table.string("status").length(20).default("pending").index();
            table.timestamp("applied_at").nullable();
            table.text("message").nullable();
            table.timestamps();
        })
        .await
}
