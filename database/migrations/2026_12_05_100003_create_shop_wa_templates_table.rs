use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("shop_wa_templates", |table| {
            table.id();
            table.foreign_id("shop_id").constrained().cascade_on_delete();
            table.string("event").length(30);
            table.text("template").nullable();
            table.timestamp("updated_at").use_current().use_current_on_update();

            table.unique(["shop_id", "event"]);
        })
        .await
}
