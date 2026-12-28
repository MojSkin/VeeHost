use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("roles", |table| {
            table.id();
            table.string("name").length(64).unique();
            table.string("label").length(128);
            table.text("description").nullable();
            table.boolean("is_system").default(false);
            table.timestamps();
        })
        .await
}
