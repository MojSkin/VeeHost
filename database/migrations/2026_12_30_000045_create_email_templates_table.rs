use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("email_templates", |table| {
            table.id();
            table.string("notification_type").length(40).unique();
            table.string("subject").length(255);
            table.text("body");
            table.timestamps();
        })
        .await
}
