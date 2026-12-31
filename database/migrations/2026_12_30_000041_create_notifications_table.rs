use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("notifications", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("title").length(255);
            table.text("body");
            table.string("level").length(20).default("info");
            table.string("action_url").length(500).nullable();
            table.timestamp("read_at").nullable();
            table.timestamps();

            table.index(["user_id", "read_at"]);
        })
        .await
}
