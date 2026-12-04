use app::models::{Branch, Plan, Shop, ShopMember, ShopRole};
use app::seeders;
use laravel::testing::prelude::*;

#[laravel::test]
async fn soklenn_seeder_is_idempotent(app: Application) -> laravel::Result<()> {
    app.seed(seeders::soklenn).await;
    seeders::soklenn().await?;

    let shops = Shop::query().filter(Shop::slug.eq("soklenn")).get().await?;
    assert_eq!(shops.len(), 1);
    assert_eq!(shops[0].name, "Soklenn");
    assert_eq!(shops[0].accent_color, "#16423c");
    assert_eq!(shops[0].timezone, "Asia/Makassar");
    assert_eq!(shops[0].order_prefix, "SKL");
    assert_eq!(shops[0].plan, Plan::Pro);

    let branches = Branch::query().filter(Branch::shop_id.eq(shops[0].id)).get().await?;
    assert_eq!(branches.len(), 1);
    assert_eq!(branches[0].name, "Soklenn Banjarbaru");

    let members = ShopMember::query()
        .filter(ShopMember::shop_id.eq(shops[0].id))
        .get()
        .await?;
    assert_eq!(members.len(), 1);
    assert_eq!(members[0].role, ShopRole::Owner);

    Ok(())
}

#[laravel::test]
async fn soklenn_seed_command_runs_idempotently(app: Application) -> laravel::Result<()> {
    app.command("soklenn:seed")
        .await
        .assert_successful()
        .assert_error_output_contains("Soklenn seeded.");

    app.command("soklenn:seed").await.assert_successful();

    let count = Shop::query().filter(Shop::slug.eq("soklenn")).count().await?;
    assert_eq!(count, 1);

    Ok(())
}
