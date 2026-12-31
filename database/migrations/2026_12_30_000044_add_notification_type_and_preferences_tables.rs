use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("notifications", |table| {
            table
                .string("notification_type")
                .length(40)
                .default("system");
        })
        .await?;

    tx.schema()
        .create("notification_preferences", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("notification_type").length(40);
            table.boolean("email_enabled").default(true);
            table.timestamps();

            table.unique(["user_id", "notification_type"]);
        })
        .await
}
