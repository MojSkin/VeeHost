use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("website_environments", |table| {
            table.id();
            table.foreign_id("website_id").constrained().cascade_on_delete();
            table.string("name").length(60);
            table.string("branch").length(120).nullable();
            table.string("document_root").length(255).nullable();
            table.string("status").length(20).default("active");
            table.timestamps();

            table.unique(["website_id", "name"]);
        })
        .await
}
