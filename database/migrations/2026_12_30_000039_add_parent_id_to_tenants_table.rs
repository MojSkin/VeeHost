use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("tenants", |table| {
            table
                .foreign_id("parent_id")
                .nullable()
                .references("tenants")
                .null_on_delete();
            table.index(["parent_id"]);
        })
        .await
}
