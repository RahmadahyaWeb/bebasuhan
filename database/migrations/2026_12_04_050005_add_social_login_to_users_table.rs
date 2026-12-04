use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.string("provider").nullable();
            table.string("provider_id").nullable();

            table.unique(["provider", "provider_id"]);
        })
        .await
}
