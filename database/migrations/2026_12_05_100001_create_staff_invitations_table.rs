use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("staff_invitations", |table| {
            table.id();
            table.foreign_id("shop_id").constrained().cascade_on_delete();
            table
                .foreign_id("branch_id")
                .nullable()
                .references("branches")
                .null_on_delete();
            table.string("email").length(255);
            table.string("token").length(64).unique();
            table
                .foreign_id("invited_by")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamp("expires_at");
            table.timestamp("accepted_at").nullable();
            table.timestamp("created_at").use_current();

            table.index(["shop_id", "created_at"]);
            table.index("email");
        })
        .await
}
