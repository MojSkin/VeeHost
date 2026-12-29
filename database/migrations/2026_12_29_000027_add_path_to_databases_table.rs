use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("databases", |table| {
            table.string("path").length(500).nullable();
        })
        .await
}
