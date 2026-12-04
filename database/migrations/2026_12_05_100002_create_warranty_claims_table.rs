use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("warranty_claims", |table| {
            table.id();
            table.foreign_id("shop_id").constrained().cascade_on_delete();
            table
                .foreign_id("source_order_id")
                .references("orders")
                .cascade_on_delete();
            table
                .foreign_id("warranty_order_id")
                .references("orders")
                .cascade_on_delete();
            table
                .foreign_id("item_id")
                .nullable()
                .references("order_items")
                .null_on_delete();
            table.text("reason");
            table.string("photo_path").length(255).nullable();
            table
                .enumeration("status", ["baru", "diproses", "selesai"])
                .default("baru");
            table.timestamp("created_at").use_current();

            table.index(["shop_id", "created_at"]);
            table.index("source_order_id");
        })
        .await
}
