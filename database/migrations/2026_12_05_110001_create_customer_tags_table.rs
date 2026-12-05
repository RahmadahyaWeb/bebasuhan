use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("customer_tags", |table| {
            table.id();
            table.foreign_id("shop_id").constrained().cascade_on_delete();
            table.foreign_id("customer_id").constrained().cascade_on_delete();
            table.string("tag").length(30);
            table.timestamp("created_at").use_current();

            table.unique(["customer_id", "tag"]);
            table.index(["shop_id", "tag"]);
        })
        .await
}
