use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("permissions", |table| {
            table.id();
            table.string("name").length(128).unique();
            table.string("label").length(160);
            table.string("group_name").length(64);
            table.timestamps();
        })
        .await
}
