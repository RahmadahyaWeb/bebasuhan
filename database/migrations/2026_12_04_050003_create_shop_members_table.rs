use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("shop_members", |table| {
            table.id();
            table.foreign_id("shop_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.enumeration("role", ["owner", "staf"]);
            table.foreign_id("branch_id").nullable().constrained().null_on_delete();
            table.timestamps();

            table.unique(["shop_id", "user_id"]);
        })
        .await
}
