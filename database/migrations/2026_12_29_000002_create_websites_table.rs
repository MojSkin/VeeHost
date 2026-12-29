use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("websites", |table| {
            table.id();
            table.foreign_id("tenant_id").constrained().cascade_on_delete();
            table.foreign_id("owner_id").nullable().references("users").null_on_delete();
            table.foreign_id("node_id").nullable().references("nodes").null_on_delete();
            table
                .foreign_id("runtime_profile_id")
                .nullable()
                .references("runtime_profiles")
                .null_on_delete();
            table.string("name");
            table.string("slug").unique();
            table.string("primary_domain").nullable().index();
            table.string("website_type").length(40).default("static").index();
            table.string("document_root").length(255).default("public");
            table.string("status").length(20).default("pending").index();
            table.string("php_version").length(20).nullable();
            table.integer("upstream_port").nullable();
            table.timestamps();
        })
        .await
}
