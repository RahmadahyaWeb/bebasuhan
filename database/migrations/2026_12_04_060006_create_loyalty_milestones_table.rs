use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("loyalty_milestones", |table| {
            table.id();
            table.foreign_id("shop_id").constrained().cascade_on_delete();
            table.integer("stamp_number");
            table.string("badge_text").length(12);
            table
                .enumeration("reward_type", ["nominal", "persen", "gratis_layanan"])
                .default("nominal");
            table.integer("reward_value").default(0);
            table
                .foreign_id("reward_service_id")
                .nullable()
                .references("services")
                .null_on_delete();
            table.string("reward_label").length(80);
            table.timestamps();

            table.unique(["shop_id", "stamp_number"]);
            table.index(["shop_id"]);
        })
        .await
}
