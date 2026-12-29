use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("ssl_certificates", |table| {
            table.id();
            table.foreign_id("website_id").constrained().cascade_on_delete();
            table.foreign_id("domain_id").constrained().cascade_on_delete();
            table.string("common_name").length(253);
            table.string("provider").length(40).default("letsencrypt");
            table.string("status").length(20).default("pending").index();
            table.boolean("auto_renew").default(true);
            table.timestamp("issued_at").nullable();
            table.timestamp("expires_at").nullable();
            table.timestamps();
        })
        .await
}
