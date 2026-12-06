use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("subscription_payments", |table| {
            table.id();
            table.foreign_id("shop_id").constrained().cascade_on_delete();
            // JJY-2612-7Q4M2X
            table.string("number").length(20).unique();
            table.enumeration("period", ["bulanan", "tahunan"]);
            table.integer("branch_count");
            table.integer("unit_price");
            table.integer("total");
            table
                .enumeration(
                    "status",
                    ["menunggu_bayar", "menunggu_verifikasi", "aktif", "ditolak", "kedaluwarsa"],
                )
                .default("menunggu_bayar");
            table.string("proof_path").length(255).nullable().unique();
            table.timestamp("proof_uploaded_at").nullable();
            table.string("reject_reason").length(255).nullable();
            table.timestamp("expires_at");
            table
                .foreign_id("created_by")
                .nullable()
                .references("users")
                .null_on_delete();
            table
                .foreign_id("verified_by")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamp("verified_at").nullable();
            table.timestamps();

            table.index(["shop_id", "created_at"]);
            table.index(["status", "created_at"]);
        })
        .await
}
