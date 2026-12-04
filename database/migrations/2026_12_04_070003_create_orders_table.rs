use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("orders", |table| {
            table.id();
            table.foreign_id("shop_id").constrained().cascade_on_delete();
            table.foreign_id("branch_id").constrained();
            table.foreign_id("customer_id").constrained();
            table.string("code").length(12).unique();
            table.char("track_token").length(22).unique();
            table.enumeration("source", ["online", "toko"]);
            table.string("status").length(30);
            table.string("pay_status").length(30).default("belum_bayar");
            table.timestamp("paid_at").nullable();
            table.enumeration("delivery", ["antar_sendiri", "pickup"]);
            table.text("pickup_address").nullable();
            table.big_integer("pickup_zone_id").unsigned().nullable();
            table.string("pickup_zone_name").length(60).nullable();
            table.date("pickup_date").nullable();
            table.string("pickup_slot").length(11).nullable();
            table.text("customer_note").nullable();
            table.integer("subtotal");
            table.integer("pickup_fee").default(0);
            table.integer("storage_fee").default(0);
            table.integer("total");
            table.string("price_note").length(255).nullable();
            table.integer("est_days").default(0);
            table.date("est_ready_date").nullable();
            table.timestamp("ready_at").nullable();
            table.integer("pickup_reminders_sent").default(0);
            table.timestamp("completed_at").nullable();
            table.big_integer("parent_order_id").unsigned().nullable();
            table.big_integer("voucher_id").unsigned().nullable();
            table.string("voucher_code").length(30).nullable();
            table.integer("discount").default(0);
            table
                .foreign_id("created_by")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamps();

            table.index(["shop_id", "status", "created_at"]);
            table.index(["shop_id", "pay_status", "created_at"]);
            table.index(["customer_id"]);
        })
        .await
}
