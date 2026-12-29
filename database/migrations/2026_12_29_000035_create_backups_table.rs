use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("backups", |table| {
            table.id();
            table.foreign_id("website_id").constrained().cascade_on_delete();
            table.string("name").length(255);
            table.string("file_path").length(1024);
            table.big_integer("size_bytes").nullable();
            table.string("checksum").length(64).nullable();
            table.boolean("encrypted").default(false);
            table.string("status").length(20).default("pending");
            table.timestamp("restored_at").nullable();
            table.timestamps();
        })
        .await
}
