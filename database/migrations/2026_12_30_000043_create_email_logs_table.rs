use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("email_logs", |table| {
            table.id();
            table.string("to_email").length(255).index();
            table.string("to_name").length(255).nullable();
            table.string("subject").length(255);
            table.text("body");
            table.string("status").length(20).default("queued").index();
            table.text("error").nullable();
            table.timestamp("sent_at").nullable();
            table.timestamps();
        })
        .await
}
