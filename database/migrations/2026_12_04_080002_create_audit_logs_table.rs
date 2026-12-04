use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("audit_logs", |table| {
            table.id();
            table.foreign_id("shop_id").constrained().cascade_on_delete();
            table
                .foreign_id("actor_user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.string("action").length(60);
            table.string("target_type").length(40);
            table.string("target_id").length(64);
            table.json("meta").nullable();
            table.timestamp("created_at").use_current();

            table.index(["shop_id", "created_at"]);
            table.index(["shop_id", "target_type", "target_id"]);
        })
        .await
}
