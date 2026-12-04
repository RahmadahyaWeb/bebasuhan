use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("vouchers", |table| {
            table.id();
            table.foreign_id("shop_id").constrained().cascade_on_delete();
            table.string("code").length(30);
            table.enumeration("type", ["persen", "nominal"]);
            table.integer("value");
            table.integer("min_spend").default(0);
            table.integer("max_uses").nullable();
            table.integer("max_uses_per_customer").default(1);
            table.timestamp("starts_at").nullable();
            table.timestamp("expires_at").nullable();
            table.string("segment").length(20).nullable();
            table
                .foreign_id("customer_id")
                .nullable()
                .constrained()
                .cascade_on_delete();
            table.string("label").length(80).nullable();
            table.boolean("active").default(true);
            table.timestamps();

            table.unique(["shop_id", "code"]);
            table.index(["customer_id"]);
        })
        .await
}
