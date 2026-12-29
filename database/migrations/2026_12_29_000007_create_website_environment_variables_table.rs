use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("website_environment_variables", |table| {
            table.id();
            table.foreign_id("website_id").constrained().cascade_on_delete();
            table.string("key").length(150);
            table.text("value").nullable();
            table.boolean("is_secret").default(false);
            table.timestamps();

            table.unique(["website_id", "key"]);
        })
        .await
}
