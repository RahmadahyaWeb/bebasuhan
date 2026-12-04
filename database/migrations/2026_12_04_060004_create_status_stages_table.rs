use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("status_stages", |table| {
            table.id();
            table.foreign_id("shop_id").constrained().cascade_on_delete();
            table.string("stage_key").length(30);
            table.string("label").length(40).nullable();
            table.boolean("active").default(true);
            table.timestamps();

            table.unique(["shop_id", "stage_key"]);
        })
        .await
}
