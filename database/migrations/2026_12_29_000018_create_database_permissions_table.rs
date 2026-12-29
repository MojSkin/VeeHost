use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("database_permissions", |table| {
            table.id();
            table.foreign_id("database_id").constrained().cascade_on_delete();
            table.foreign_id("database_user_id").constrained().cascade_on_delete();
            table.string("privilege").length(40).default("all");
            table.timestamps();

            table.unique(["database_id", "database_user_id", "privilege"]);
        })
        .await
}
