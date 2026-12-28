use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("nodes", |table| {
            table.string("token_hash").nullable();
        })
        .await?;

    tx.schema()
        .alter("node_jobs", |table| {
            table.text("output").nullable();
        })
        .await
}
