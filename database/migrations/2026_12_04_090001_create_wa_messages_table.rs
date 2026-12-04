use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("wa_messages", |table| {
            table.id();
            table
                .foreign_id("shop_id")
                .nullable()
                .constrained()
                .cascade_on_delete();
            table
                .foreign_id("order_id")
                .nullable()
                .constrained()
                .null_on_delete();
            table.string("to_phone").length(20);
            table.text("body");
            table.enumeration("kind", ["order_notice", "owner_notice", "bot_reply", "system_alert"]);
            table
                .enumeration("status", ["queued", "sending", "sent", "failed"])
                .default("queued");
            table.integer("attempts").default(0);
            table.timestamp("next_retry_at").nullable();
            table.text("last_error").nullable();
            table.string("provider_id").length(100).nullable();
            table.timestamp("sent_at").nullable();
            table.timestamp("created_at").use_current();

            table.index(["status", "next_retry_at", "created_at"]);
            table.index(["shop_id", "created_at"]);
            table.index(["status", "sent_at"]);
        })
        .await
}
