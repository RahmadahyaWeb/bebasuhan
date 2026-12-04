use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("shops", |table| {
            table.id();
            table.string("slug").length(40).unique();
            table.string("name").length(100);
            table.char("accent_color").length(7).default("#141414");
            table.string("timezone").length(64).default("Asia/Jakarta");
            table.json("opening_hours").nullable();
            table.text("qris_static").nullable();
            table.string("maps_url").length(500).nullable();
            table.string("google_place_id").length(255).nullable();
            table.string("owner_wa_code").length(60).nullable();
            table.timestamp("owner_wa_code_expires_at").nullable();
            table.string("owner_wa_phone").length(20).nullable();
            table.text("description").nullable();
            table.string("logo").length(255).nullable();
            table.string("banner").length(255).nullable();
            table.string("instagram").length(30).nullable();
            table.string("tiktok").length(30).nullable();
            table.string("order_prefix").length(5).default("JJY");
            table.enumeration("plan", ["gratis", "pro"]).default("gratis");
            table.timestamp("pro_until").nullable();
            table.enumeration("pro_period", ["bulanan", "tahunan"]).nullable();
            table.timestamp("pro_notice7_for").nullable();
            table.timestamp("pro_notice1_for").nullable();
            table.timestamp("suspended_at").nullable();
            table.string("suspend_reason").length(255).nullable();
            table.integer("warranty_days").default(0);
            table.integer("pickup_reminder_days").nullable();
            table.integer("storage_fee_start_days").nullable();
            table.integer("storage_fee_per_day").default(0);
            table.timestamps();
        })
        .await
}
