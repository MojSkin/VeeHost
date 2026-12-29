use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("otp_codes", |table| {
            table.id();
            table.string("phone").length(32).index();
            table.string("code").length(12);
            table.timestamp("expires_at").index();
            table.boolean("used").default(false);
            table.timestamps();
        })
        .await
}
