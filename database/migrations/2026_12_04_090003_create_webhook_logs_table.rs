use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("webhook_logs", |table| {
            table.id();
            table.string("provider").length(40);
            table.string("event_id").length(128).unique();
            table.json("payload");
            table.timestamp("processed_at").nullable();
            table.string("status").length(30).default("received");
            table.text("error").nullable();
            table.timestamp("created_at").use_current();

            table.index(["provider", "created_at"]);
        })
        .await
}
