use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("website_releases", |table| {
            table.id();
            table.foreign_id("website_id").constrained().cascade_on_delete();
            table.string("version").length(60);
            table.string("path").length(500);
            table.string("commit_hash").length(80).nullable();
            table.string("status").length(20).default("pending").index();
            table.timestamp("deployed_at").nullable();
            table.timestamps();

            table.unique(["website_id", "version"]);
        })
        .await
}
