use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("campaign_queue", |table| {
            table.id();
            table.foreign_id("shop_id").constrained().cascade_on_delete();
            table.foreign_id("campaign_id").constrained().cascade_on_delete();
            table.foreign_id("customer_id").constrained().cascade_on_delete();
            table.text("message");
            table
                .enumeration("status", ["menunggu", "terkirim", "dilewati"])
                .default("menunggu");
            table.string("dedupe_key").length(40).default("");
            table.timestamp("sent_at").nullable();
            table
                .foreign_id("sent_by")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamp("created_at").use_current();

            table.unique(["campaign_id", "customer_id", "dedupe_key"]);
            table.index(["shop_id", "status", "created_at"]);
        })
        .await
}
