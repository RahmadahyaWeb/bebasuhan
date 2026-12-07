use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("standee_requests", |table| {
            table.id();
            table.foreign_id("shop_id").constrained().cascade_on_delete();
            table.foreign_id("branch_id").constrained().cascade_on_delete();
            table.string("recipient_name").length(100);
            table.string("phone").length(20);
            table.text("address");
            table.integer("quantity");
            table.integer("free_quantity").default(0);
            table
                .enumeration("status", ["baru", "diproses", "dikirim", "batal"])
                .default("baru");
            table.string("admin_note").length(255).nullable();
            table
                .foreign_id("created_by")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamps();

            table.index(["shop_id", "created_at"]);
            table.index(["status", "created_at"]);
        })
        .await
}
