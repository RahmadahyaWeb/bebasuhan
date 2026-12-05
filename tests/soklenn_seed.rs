use app::models::{
    Branch, Campaign, Customer, Expense, GalleryPhoto, Plan, Review, Service, Shop, ShopMember, ShopPhoto, ShopRole,
    Voucher,
};
use app::seeders;
use app::services::uploads::UPLOADS_DISK;
use laravel::storage;
use laravel::testing::prelude::*;

#[laravel::test]
async fn soklenn_seeder_is_idempotent(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(UPLOADS_DISK)?;
    app.seed(seeders::soklenn).await;
    seeders::soklenn().await?;

    let shops = Shop::query().filter(Shop::slug.eq("soklenn")).get().await?;
    assert_eq!(shops.len(), 1);
    assert_eq!(shops[0].name, "Soklenn");
    assert_eq!(shops[0].accent_color, "#16423c");
    assert_eq!(shops[0].timezone, "Asia/Makassar");
    assert_eq!(shops[0].order_prefix, "SKL");
    assert_eq!(shops[0].plan, Plan::Pro);
    assert!(shops[0].logo.is_some());

    let branches = Branch::query().filter(Branch::shop_id.eq(shops[0].id)).get().await?;
    assert_eq!(branches.len(), 2);
    assert_eq!(branches[0].name, "Soklenn Banjarbaru");
    assert_eq!(branches[1].name, "Soklenn Martapura");

    let members = ShopMember::query()
        .filter(ShopMember::shop_id.eq(shops[0].id))
        .get()
        .await?;
    assert_eq!(members.len(), 2);
    assert_eq!(members[0].role, ShopRole::Owner);
    assert_eq!(members[1].role, ShopRole::Staf);
    assert_eq!(members[1].branch_id, Some(branches[0].id));

    assert_eq!(
        Service::query()
            .filter(Service::shop_id.eq(shops[0].id))
            .count()
            .await?,
        2
    );
    assert_eq!(
        GalleryPhoto::query()
            .filter(GalleryPhoto::shop_id.eq(shops[0].id))
            .count()
            .await?,
        3
    );
    assert_eq!(
        ShopPhoto::query()
            .filter(ShopPhoto::shop_id.eq(shops[0].id))
            .count()
            .await?,
        3
    );

    Ok(())
}

#[laravel::test]
async fn soklenn_seed_command_runs_idempotently(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(UPLOADS_DISK)?;
    app.command("soklenn:seed")
        .await
        .assert_successful()
        .assert_error_output_contains("Soklenn seeded.");

    app.command("soklenn:seed").await.assert_successful();

    let count = Shop::query().filter(Shop::slug.eq("soklenn")).count().await?;
    assert_eq!(count, 1);

    // Phase 6 demo data, seeded once.
    let shop = Shop::query().filter(Shop::slug.eq("soklenn")).first_or_fail().await?;
    let id = shop.id;
    assert_eq!(Customer::query().filter(Customer::shop_id.eq(id)).count().await?, 5);
    assert_eq!(Voucher::query().filter(Voucher::shop_id.eq(id)).count().await?, 2);
    assert_eq!(Expense::query().filter(Expense::shop_id.eq(id)).count().await?, 4);
    assert_eq!(Review::query().filter(Review::shop_id.eq(id)).count().await?, 1);
    assert_eq!(Campaign::query().filter(Campaign::shop_id.eq(id)).count().await?, 1);
    assert!(shop.google_place_id.is_some());

    Ok(())
}
