use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("loyalty_stamp_rewards", |table| {
            table.id();
            table.foreign_id("shop_id").constrained().cascade_on_delete();
            table
                .foreign_id("stamp_id")
                .references("loyalty_stamps")
                .cascade_on_delete();
            table.integer("stamp_number");
            table.foreign_id("voucher_id").constrained().cascade_on_delete();
            table.timestamp("created_at").use_current();

            table.index(["stamp_id"]);
        })
        .await
}
