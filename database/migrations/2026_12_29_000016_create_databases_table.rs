use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("databases", |table| {
            table.id();
            table.foreign_id("tenant_id").constrained().cascade_on_delete();
            table
                .foreign_id("website_id")
                .nullable()
                .references("websites")
                .cascade_on_delete();
            table.string("name").length(120);
            table.string("engine").length(20).default("postgresql").index();
            table.string("charset").length(40).nullable();
            table.string("status").length(20).default("pending").index();
            table.big_integer("size_bytes").nullable();
            table.timestamps();

            table.unique(["tenant_id", "name"]);
        })
        .await
}
