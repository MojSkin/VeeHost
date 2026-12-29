use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("database_backups", |table| {
            table.timestamp("restored_at").nullable();
        })
        .await
}