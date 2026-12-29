use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("processes", |table| {
            table.id();
            table.foreign_id("website_id").constrained().cascade_on_delete();
            table.string("command").length(500);
            table.string("status").length(20).default("pending").index();
            table.timestamps();
        })
        .await
}
