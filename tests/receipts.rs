use app::actions::orders::{self, OnlineOrderInput};
use app::models::{
    Branch, DeliveryKind, Order, PayStatus, PickupZone, Plan, Service, Shop, ShopMember, ShopRole, User, Voucher,
    VoucherType,
};
use app::support::format::{add_days, today_in};
use app::support::order_rules::price_service_quantities;
use app::support::privacy::mask_address;
use app::support::tenant::ShopScope;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

#[laravel::test]
async fn public_and_dashboard_receipts_render_and_enforce_privacy_and_isolation(
    app: Application,
) -> laravel::Result<()> {
    let owner_a = User::factory().create().await?;
    let owner_b = User::factory().create().await?;

    let shop_a = create!(Shop {
        slug: "nota-shop-a",
        name: "Nota Studio",
        accent_color: "#16423c",
        timezone: "Asia/Makassar",
        order_prefix: "NTA",
        plan: Plan::Pro,
    })
    .await?;
    let shop_b = create!(Shop {
        slug: "nota-shop-b",
        name: "Nota Shop B",
        accent_color: "#141414",
        timezone: "Asia/Jakarta",
        order_prefix: "NTB",
        plan: Plan::Pro,
    })
    .await?;

    create!(ShopMember {
        shop: &shop_a,
        user: &owner_a,
        role: ShopRole::Owner,
    })
    .await?;
    create!(ShopMember {
        shop: &shop_b,
        user: &owner_b,
        role: ShopRole::Owner,
    })
    .await?;

    let branch_a = create!(Branch {
        shop: &shop_a,
        name: "Cabang Banjarbaru",
        address: Some("Jl. Ambulung No. 12".to_owned()),
        whatsapp: Some("6281111111111".to_owned()),
    })
    .await?;
    let service = create!(Service {
        shop: &shop_a,
        name: "Deep Clean",
        price: 50_000,
        est_days: 3,
        active: true,
    })
    .await?;
    let zone = create!(PickupZone {
        shop: &shop_a,
        name: "Landasan Ulin",
        fee: 15_000,
        active: true,
    })
    .await?;
    create!(Voucher {
        shop: &shop_a,
        code: "HEMAT10",
        kind: VoucherType::Nominal,
        value: 10_000,
        active: true,
    })
    .await?;

    let priced = price_service_quantities(std::slice::from_ref(&service), &[(service.id, 1)]).unwrap();
    let pickup_date = add_days(today_in(&shop_a.timezone), 1);
    let order = orders::create_online_order(
        &shop_a,
        &branch_a,
        OnlineOrderInput {
            priced,
            delivery: DeliveryKind::Pickup,
            pickup_address: Some("Jl. A. Yani Km 35 No. 42 Banjarbaru".to_owned()),
            pickup_zone: Some(zone),
            pickup_date: Some(pickup_date),
            pickup_slot: Some("09:00-12:00".to_owned()),
            customer_name: "Budi Santoso".to_owned(),
            customer_phone: "6281234569988".to_owned(),
            customer_note: Some("Hati-hati bagian midsole".to_owned()),
            voucher_code: Some("HEMAT10".to_owned()),
        },
    )
    .await?
    .unwrap();

    let scope_a = ShopScope::for_user(&owner_a, shop_a.id).await?;
    assert!(orders::accept_order(&scope_a, order.id, None).await?);

    let mut ord = Order::find_or_fail(order.id).await?;
    update!(ord {
        pay_status: PayStatus::Lunas,
        paid_at: Some(laravel::now()),
    })
    .await?;

    let masked = mask_address("Jl. A. Yani Km 35 No. 42 Banjarbaru");

    // 1. Public receipt (/t/{token}/nota): renders print-ready receipt with masked PII.
    app.get(format!("/t/{}/nota", ord.track_token))
        .header("host", "nota-shop-a.localhost:8000")
        .await
        .assert_ok()
        .assert_see("receipt-sheet")
        .assert_see("Cetak nota")
        .assert_see(&ord.code)
        .assert_see("Lunas")
        .assert_see("Budi")
        .assert_see(&masked)
        .assert_see("Deep Clean")
        .assert_see("HEMAT10")
        .assert_see("Rp55.000")
        .assert_dont_see("Santoso")
        .assert_dont_see("081234569988")
        .assert_dont_see("0812-3456-9988")
        .assert_dont_see("Hati-hati bagian midsole");

    // Wrong shop or bare order code -> 404.
    app.get(format!("/t/{}/nota", ord.track_token))
        .header("host", "nota-shop-b.localhost:8000")
        .await
        .assert_not_found();
    app.get(format!("/t/{}/nota", ord.code))
        .header("host", "nota-shop-a.localhost:8000")
        .await
        .assert_not_found();

    // 2. Dashboard receipt (/order/{id}/nota): requires auth, isolates tenant, shows full details.
    app.get(format!("/order/{}/nota", ord.id))
        .header("host", "app.localhost:8000")
        .await
        .assert_redirect_to("/masuk");

    app.get(format!("/order/{}/nota", ord.id))
        .acting_as(&owner_b)
        .header("host", "app.localhost:8000")
        .await
        .assert_not_found();

    app.get(format!("/order/{}/nota", ord.id))
        .acting_as(&owner_a)
        .header("host", "app.localhost:8000")
        .await
        .assert_ok()
        .assert_see("receipt-sheet")
        .assert_see(&ord.code)
        .assert_see("Budi Santoso")
        .assert_see("0812-3456-9988")
        .assert_see("Jl. A. Yani Km 35 No. 42 Banjarbaru")
        .assert_see("Hati-hati bagian midsole");

    Ok(())
}
