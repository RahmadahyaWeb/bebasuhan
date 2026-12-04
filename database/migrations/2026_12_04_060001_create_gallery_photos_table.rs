use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("gallery_photos", |table| {
            table.id();
            table.foreign_id("shop_id").constrained().cascade_on_delete();
            table.string("before_photo").length(255);
            table.string("after_photo").length(255);
            table.string("caption").length(120).nullable();
            table.integer("sort_order").default(0);
            table.timestamps();

            table.index(["shop_id", "sort_order"]);
        })
        .await
}
