use laravel::db::AnyTransaction;

/// Platform-wide admin actions (WA slot, send limits) have no shop.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("audit_logs", |table| {
            table.big_integer("shop_id").unsigned().nullable().change();
        })
        .await
}
