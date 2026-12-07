use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("platform_wa_templates", |table| {
            table.id();
            table.string("event").length(30).unique();
            table.text("template").nullable();
            table.timestamp("created_at").use_current();
            table.timestamp("updated_at").use_current().use_current_on_update();
        })
        .await
}
