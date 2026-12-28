use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("tenants", |table| {
            table.id();
            table.string("name");
            table.string("slug").unique();
            table.foreign_id("owner_id").nullable().references("users").null_on_delete();
            table.string("status").length(20).default("active");
            table.timestamps();
        })
        .await
}
