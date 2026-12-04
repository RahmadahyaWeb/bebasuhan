use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("wa_optins", |table| {
            table.id();
            table.foreign_id("shop_id").constrained().cascade_on_delete();
            table.string("phone").length(20);
            table.enumeration("status", ["aktif", "berhenti"]).default("aktif");
            table
                .foreign_id("source_order_id")
                .nullable()
                .references("orders")
                .null_on_delete();
            table.timestamp("updated_at").use_current().use_current_on_update();

            table.unique(["shop_id", "phone"]);
            table.index("phone");
        })
        .await
}
