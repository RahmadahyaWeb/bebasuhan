use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("payment_proofs", |table| {
            table.id();
            table.foreign_id("shop_id").constrained().cascade_on_delete();
            table.foreign_id("order_id").constrained().cascade_on_delete();
            table.string("path").length(255).unique();
            table
                .enumeration("status", ["menunggu", "disetujui", "ditolak"])
                .default("menunggu");
            table.string("reject_reason").length(255).nullable();
            table
                .foreign_id("verified_by")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamp("verified_at").nullable();
            table.timestamp("created_at").use_current();

            table.index(["order_id", "created_at"]);
            table.index(["shop_id", "status", "created_at"]);
        })
        .await
}
