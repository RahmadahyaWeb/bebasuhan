use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("order_photos", |table| {
            table.id();
            table.foreign_id("shop_id").constrained().cascade_on_delete();
            table.foreign_id("order_id").constrained().cascade_on_delete();
            table
                .foreign_id("item_id")
                .references("order_items")
                .cascade_on_delete();
            table.enumeration("kind", ["before", "after"]);
            table.string("path").length(255);
            table.boolean("share_allowed").default(false);
            table.timestamp("created_at").use_current();

            table.index(["order_id", "item_id"]);
            table.index(["shop_id"]);
        })
        .await
}
