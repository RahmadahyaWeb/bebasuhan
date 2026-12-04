use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("services", |table| {
            table.id();
            table.foreign_id("shop_id").constrained().cascade_on_delete();
            table.string("name").length(100);
            table.integer("price");
            table.integer("est_days");
            table.string("photo").length(255).nullable();
            table.boolean("active").default(true);
            table.integer("sort_order").default(0);
            table.timestamps();

            table.index(["shop_id", "sort_order"]);
        })
        .await
}
