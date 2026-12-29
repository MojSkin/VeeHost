use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("ssl_renewals", |table| {
            table.id();
            table.foreign_id("ssl_certificate_id").constrained().cascade_on_delete();
            table.string("status").length(20).default("pending").index();
            table.timestamp("attempted_at").nullable();
            table.text("message").nullable();
            table.timestamps();
        })
        .await
}
