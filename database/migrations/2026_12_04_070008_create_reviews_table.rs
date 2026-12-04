use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("reviews", |table| {
            table.id();
            table.foreign_id("shop_id").constrained().cascade_on_delete();
            table.foreign_id("order_id").unique().constrained().cascade_on_delete();
            table.foreign_id("customer_id").constrained().cascade_on_delete();
            table.integer("rating");
            table.text("comment").nullable();
            table.boolean("hidden").default(false);
            table.timestamps();

            table.index(["shop_id", "hidden", "created_at"]);
        })
        .await
}
