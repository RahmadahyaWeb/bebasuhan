use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("loyalty_programs", |table| {
            table.id();
            table.foreign_id("shop_id").unique().constrained().cascade_on_delete();
            table.boolean("active").default(false);
            table.enumeration("mode", ["per_pasang", "per_order"]).default("per_pasang");
            table.integer("target_stamps").default(10);
            table
                .enumeration("after_full_mode", ["auto_reset_carry", "auto_reset", "stop"])
                .default("auto_reset_carry");
            table.string("card_title").length(60).default("Kartu Stempel");
            table.string("card_bg_color").length(7).default("#173558");
            table.string("card_accent_color").length(7).default("#ea580c");
            table.integer("card_columns").default(5);
            table
                .enumeration("stamp_icon", ["check", "star", "sparkle", "logo"])
                .default("check");
            table.string("card_note").length(240).nullable();
            table.enumeration("reward_type", ["nominal", "persen"]).default("nominal");
            table.integer("reward_value").default(0);
            table.string("reward_label").length(80).default("");
            table.integer("valid_days").default(30);
            table.timestamps();
        })
        .await
}
