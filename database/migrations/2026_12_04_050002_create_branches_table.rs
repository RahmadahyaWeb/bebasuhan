use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("branches", |table| {
            table.id();
            table.foreign_id("shop_id").constrained().cascade_on_delete();
            table.string("name").length(100);
            table.text("address").nullable();
            table.string("whatsapp").length(20).nullable();
            table.timestamps();

            table.index(["shop_id"]);
        })
        .await
}
