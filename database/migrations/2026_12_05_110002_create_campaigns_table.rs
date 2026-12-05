use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("campaigns", |table| {
            table.id();
            table.foreign_id("shop_id").constrained().cascade_on_delete();
            table.string("name").length(80);
            table.enumeration("kind", ["manual", "cuci_ulang", "ajakan_balik", "ulang_tahun"]);
            table.string("target_segment").length(20).nullable();
            table.string("target_tag").length(30).nullable();
            table.text("message_template");
            table
                .foreign_id("voucher_id")
                .nullable()
                .references("vouchers")
                .null_on_delete();
            table.integer("trigger_days").nullable();
            table.boolean("active").default(true);
            table.timestamp("created_at").use_current();

            table.index(["shop_id", "kind"]);
        })
        .await
}
