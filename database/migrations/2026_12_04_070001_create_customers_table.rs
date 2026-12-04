use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("customers", |table| {
            table.id();
            table.foreign_id("shop_id").constrained().cascade_on_delete();
            table.string("name").length(100);
            table.string("phone").length(20);
            table.text("note").nullable();
            table.timestamp("anonymized_at").nullable();
            table.date("birth_date").nullable();
            table.boolean("promo_opt_out").default(false);
            table.timestamps();

            table.unique(["shop_id", "phone"]);
            table.index(["phone"]);
        })
        .await
}
