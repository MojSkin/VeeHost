use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("runtime_profiles", |table| {
            table.id();
            table.string("name");
            table.string("kind").length(40).index();
            table.string("version").length(40).nullable();
            table.string("status").length(20).default("active");
            table.boolean("supported").default(true);
            table.text("capabilities").nullable();
            table.timestamps();
        })
        .await
}
