use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("order_status_logs", |table| {
            table.id();
            table.foreign_id("shop_id").constrained().cascade_on_delete();
            table.foreign_id("order_id").constrained().cascade_on_delete();
            table.string("from_status").length(30).nullable();
            table.string("to_status").length(30);
            table.string("note").length(255).nullable();
            table
                .foreign_id("user_id")
                .nullable()
                .constrained()
                .null_on_delete();
            table.timestamp("created_at").use_current();

            table.index(["order_id", "created_at"]);
        })
        .await
}
