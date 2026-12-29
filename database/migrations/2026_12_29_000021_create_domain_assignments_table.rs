use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("domain_assignments", |table| {
            table.id();
            table.foreign_id("domain_id").constrained().cascade_on_delete();
            table.foreign_id("website_id").constrained().cascade_on_delete();
            table.string("role").length(20).default("primary");
            table.string("status").length(20).default("active");
            table.timestamps();

            table.unique(["domain_id", "website_id"]);
        })
        .await
}
