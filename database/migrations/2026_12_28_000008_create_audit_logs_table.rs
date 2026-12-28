use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("audit_logs", |table| {
            table.id();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.string("actor_name").nullable();
            table.string("actor_email").nullable();
            table.string("action").length(120).index();
            table.text("description").nullable();
            table.timestamps();
        })
        .await
}
