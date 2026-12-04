use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("order_items", |table| {
            table.id();
            table.foreign_id("shop_id").constrained().cascade_on_delete();
            table.foreign_id("order_id").constrained().cascade_on_delete();
            table.integer("pair_no");
            table.json("services");
            table.integer("price");
            table.string("condition_note").length(255).nullable();
            table.timestamps();

            table.index(["order_id", "pair_no"]);
        })
        .await
}
