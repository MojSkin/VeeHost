use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("translations", |table| {
            table.id();
            table.string("locale").length(16);
            table.text("key");
            table.text("value");
            table.timestamps();

            table.unique(["locale", "key"]);
        })
        .await
}
