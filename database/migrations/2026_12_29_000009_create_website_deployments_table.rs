use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("website_deployments", |table| {
            table.id();
            table.foreign_id("website_id").constrained().cascade_on_delete();
            table
                .foreign_id("release_id")
                .nullable()
                .references("website_releases")
                .null_on_delete();
            table.string("method").length(30).default("zip");
            table.string("status").length(20).default("pending").index();
            table.text("source").nullable();
            table.text("log").nullable();
            table.timestamp("started_at").nullable();
            table.timestamp("finished_at").nullable();
            table.timestamps();
        })
        .await
}
