use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("email_templates", |table| {
            table.drop_unique(["notification_type"]);
        })
        .await?;

    tx.schema()
        .alter("email_templates", |table| {
            table.string("locale").length(16).default("en");
        })
        .await?;

    tx.schema()
        .alter("email_templates", |table| {
            table.unique(["notification_type", "locale"]);
        })
        .await
}
