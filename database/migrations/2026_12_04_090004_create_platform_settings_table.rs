use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("platform_settings", |table| {
            table.id();
            table
                .enumeration("active_wa_slot", ["primary", "backup"])
                .default("primary");
            table.string("primary_wa_number").length(20).nullable();
            table.string("backup_wa_number").length(20).nullable();
            table.string("wa_device_status").length(30).default("unknown");
            table.timestamp("wa_last_checked_at").nullable();
            table.timestamp("wa_failover_at").nullable();
            table.integer("hourly_limit").default(30);
            table.integer("daily_limit").default(200);
            table.timestamp("updated_at").use_current().use_current_on_update();
        })
        .await
}
