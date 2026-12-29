use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("database_users", |table| {
            table.id();
            table.foreign_id("tenant_id").constrained().cascade_on_delete();
            table
                .foreign_id("database_id")
                .nullable()
                .references("databases")
                .cascade_on_delete();
            table.string("username").length(120);
            table.string("host").length(120).default("localhost");
            table.text("password_encrypted").nullable();
            table.string("status").length(20).default("active").index();
            table.timestamps();

            table.unique(["tenant_id", "username"]);
        })
        .await
}
