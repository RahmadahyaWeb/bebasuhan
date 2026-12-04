use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("voucher_redemptions", |table| {
            table.id();
            table.foreign_id("shop_id").constrained().cascade_on_delete();
            table.foreign_id("voucher_id").constrained().cascade_on_delete();
            table.foreign_id("order_id").unique().constrained().cascade_on_delete();
            table.foreign_id("customer_id").constrained().cascade_on_delete();
            table.integer("discount");
            table.timestamp("created_at").use_current();

            table.index(["voucher_id", "customer_id"]);
        })
        .await
}
