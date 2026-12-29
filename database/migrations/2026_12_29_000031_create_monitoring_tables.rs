use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("monitoring_metrics", |table| {
            table.id();
            table.foreign_id("node_id").nullable().references("nodes").cascade_on_delete();
            table.foreign_id("website_id").nullable().references("websites").cascade_on_delete();
            table.string("metric").length(40).index();
            table.integer("value");
            table.timestamp("recorded_at").index();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("monitoring_alerts", |table| {
            table.id();
            table.foreign_id("node_id").nullable().references("nodes").cascade_on_delete();
            table.foreign_id("website_id").nullable().references("websites").cascade_on_delete();
            table.string("metric").length(40).index();
            table.string("severity").length(20);
            table.string("message").length(500);
            table.integer("value");
            table.integer("threshold");
            table.string("status").length(20).default("open").index();
            table.timestamp("triggered_at").index();
            table.timestamp("resolved_at").nullable();
            table.timestamps();
        })
        .await
}
