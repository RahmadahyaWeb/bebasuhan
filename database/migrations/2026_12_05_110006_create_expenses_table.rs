use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("expenses", |table| {
            table.id();
            table.foreign_id("shop_id").constrained().cascade_on_delete();
            table.foreign_id("branch_id").constrained();
            table.enumeration("category", ["sabun_bahan", "gaji", "sewa", "listrik", "lainnya"]);
            table.integer("amount");
            table.date("expense_date");
            table.string("note").length(255).nullable();
            table
                .foreign_id("created_by")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamp("created_at").use_current();

            table.index(["shop_id", "expense_date"]);
            table.index(["branch_id"]);
        })
        .await
}
