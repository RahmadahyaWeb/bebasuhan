use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("usage_counters", |table| {
            table.id();
            table.foreign_id("shop_id").constrained().cascade_on_delete();
            table.foreign_id("branch_id").constrained().cascade_on_delete();
            // "YYYY-MM" in the shop's timezone
            table.char("period").length(7);
            table.integer("n").default(0);

            table.unique(["shop_id", "branch_id", "period"]);
        })
        .await
}
