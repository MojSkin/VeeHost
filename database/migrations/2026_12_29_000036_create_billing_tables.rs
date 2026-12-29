use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("plans", |table| {
            table.id();
            table.string("name").length(120);
            table.string("slug").length(120).unique();
            table.text("description").nullable();
            table.big_integer("price_cents").default(0);
            table.string("currency").length(3).default("USD");
            table.string("billing_cycle").length(20).default("monthly");
            table.string("status").length(20).default("active").index();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("plan_limits", |table| {
            table.id();
            table.foreign_id("plan_id").constrained().cascade_on_delete();
            table.string("resource").length(60);
            table.big_integer("limit_value").default(0);
            table.timestamps();
            table.unique(["plan_id", "resource"]);
        })
        .await?;

    tx.schema()
        .create("subscriptions", |table| {
            table.id();
            table.foreign_id("tenant_id").constrained().cascade_on_delete();
            table.foreign_id("plan_id").constrained().cascade_on_delete();
            table.string("status").length(20).default("active").index();
            table.timestamp("starts_at");
            table.timestamp("ends_at").nullable();
            table.big_integer("price_cents").default(0);
            table.string("currency").length(3).default("USD");
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("invoices", |table| {
            table.id();
            table.foreign_id("tenant_id").constrained().cascade_on_delete();
            table.foreign_id("subscription_id").nullable().references("subscriptions").null_on_delete();
            table.string("number").length(60).unique();
            table.big_integer("amount_cents").default(0);
            table.string("currency").length(3).default("USD");
            table.string("status").length(20).default("issued").index();
            table.timestamp("issued_at");
            table.timestamp("due_at").nullable();
            table.timestamp("paid_at").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("payments", |table| {
            table.id();
            table.foreign_id("invoice_id").constrained().cascade_on_delete();
            table.big_integer("amount_cents").default(0);
            table.string("method").length(30).default("manual");
            table.string("status").length(20).default("pending").index();
            table.string("reference").length(120).nullable();
            table.timestamp("paid_at").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("usage_records", |table| {
            table.id();
            table.foreign_id("tenant_id").constrained().cascade_on_delete();
            table.string("metric").length(60).index();
            table.big_integer("value").default(0);
            table.timestamp("recorded_at").index();
            table.timestamps();
        })
        .await
}
