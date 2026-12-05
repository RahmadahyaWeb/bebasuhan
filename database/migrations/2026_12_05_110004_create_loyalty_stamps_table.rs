use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("loyalty_stamps", |table| {
            table.id();
            table.foreign_id("shop_id").constrained().cascade_on_delete();
            table.foreign_id("customer_id").constrained().cascade_on_delete();
            // Null for manual resets; unique so an order is stamped at most once.
            table
                .foreign_id("order_id")
                .nullable()
                .unique()
                .constrained()
                .cascade_on_delete();
            table.integer("stamps_delta");
            table
                .foreign_id("reward_voucher_id")
                .nullable()
                .references("vouchers")
                .null_on_delete();
            table.timestamp("created_at").use_current();

            table.index(["shop_id", "customer_id"]);
        })
        .await
}
