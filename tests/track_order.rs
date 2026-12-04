use app::actions::orders::{self, OnlineOrderInput};
use app::models::{
    Branch, DeliveryKind, Order, OrderItem, OrderPhoto, OrderPhotoKind, PickupZone, Plan, Service, Shop, ShopMember,
    ShopRole, User, Voucher, VoucherType,
};
use app::services::uploads::{self, UPLOADS_DISK, UploadKind};
use app::support::format::{add_days, format_datetime_tz, today_in};
use app::support::order_rules::price_service_quantities;
use app::support::order_status::OrderStatus;
use app::support::privacy::mask_address;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;

#[laravel::test]
async fn public_tracking_renders_timeline_items_photos_receipt_with_masked_privacy(
    app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake(UPLOADS_DISK)?;
    let owner = User::factory().create().await?;

    let shop = create!(Shop {
        slug: "track-shop",
        name: "Track Studio",
        accent_color: "#16423c",
        timezone: "Asia/Makassar",
        order_prefix: "TRK",
        plan: Plan::Pro,
    })
    .await?;
    let other_shop = create!(Shop {
        slug: "other-track-shop",
        name: "Other Track Studio",
        accent_color: "#141414",
        timezone: "Asia/Jakarta",
        order_prefix: "OTH",
    })
    .await?;
    create!(ShopMember {
        shop: &shop,
        user: &owner,
        role: ShopRole::Owner,
    })
    .await?;

    let branch = create!(Branch {
        shop: &shop,
        name: "Pusat",
        whatsapp: Some("6281111111111".to_owned()),
    })
    .await?;
    let service = create!(Service {
        shop: &shop,
        name: "Deep Clean",
        price: 50_000,
        est_days: 3,
        active: true,
    })
    .await?;
    let zone = create!(PickupZone {
        shop: &shop,
        name: "Landasan Ulin",
        fee: 15_000,
        active: true,
    })
    .await?;
    create!(Voucher {
        shop: &shop,
        code: "HEMAT10",
        kind: VoucherType::Nominal,
        value: 10_000,
        active: true,
    })
    .await?;

    let priced = price_service_quantities(std::slice::from_ref(&service), &[(service.id, 1)]).unwrap();
    let pickup_date = add_days(today_in(&shop.timezone), 1);
    let order = orders::create_online_order(
        &shop,
        &branch,
        OnlineOrderInput {
            priced,
            delivery: DeliveryKind::Pickup,
            pickup_address: Some("Jl. A. Yani Km 35 No. 42 Banjarbaru".to_owned()),
            pickup_zone: Some(zone),
            pickup_date: Some(pickup_date),
            pickup_slot: Some("09:00-12:00".to_owned()),
            customer_name: "Budi Santoso".to_owned(),
            customer_phone: "6281234569988".to_owned(),
            customer_note: Some("Tolong hati-hati dengan suede".to_owned()),
            voucher_code: Some("HEMAT10".to_owned()),
        },
    )
    .await?
    .unwrap();

    let scope = app::support::tenant::ShopScope::for_user(&owner, shop.id).await?;
    assert!(orders::accept_order(&scope, order.id, None).await?);
    assert_eq!(
        orders::update_order_statuses(&scope, &[order.id], OrderStatus::Dicuci)
            .await?
            .unwrap(),
        1
    );

    let reloaded = Order::find_or_fail(order.id).await?;
    let item = OrderItem::query()
        .filter(OrderItem::order_id.eq(order.id))
        .first_or_fail()
        .await?;

    let dummy_png = [
        0x89u8, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00,
        0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00,
        0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D,
        0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    let before_key = uploads::save_image(UploadKind::Order, dummy_png.to_vec())
        .await?
        .unwrap();
    let after_key = uploads::save_image(UploadKind::Order, dummy_png.to_vec())
        .await?
        .unwrap();

    create!(OrderPhoto {
        shop: &shop,
        order: &reloaded,
        item: &item,
        kind: OrderPhotoKind::Before,
        path: before_key.clone(),
        created_at: laravel::now(),
    })
    .await?;
    create!(OrderPhoto {
        shop: &shop,
        order: &reloaded,
        item: &item,
        kind: OrderPhotoKind::After,
        path: after_key.clone(),
        created_at: laravel::now(),
    })
    .await?;

    let expected_tz_time = format_datetime_tz(reloaded.updated_at, &shop.timezone);
    let expected_masked = mask_address("Jl. A. Yani Km 35 No. 42 Banjarbaru");

    // Tokenized link renders full tracking page with masked PII and shop-timezone timestamps.
    app.get(format!("/t/{}", reloaded.track_token))
        .header("host", "track-shop.localhost:8000")
        .await
        .assert_ok()
        .assert_see(&reloaded.code)
        .assert_see("Dicuci")
        .assert_see("Budi")
        .assert_see(&expected_masked)
        .assert_see(&expected_tz_time)
        .assert_see("Deep Clean")
        .assert_see("HEMAT10")
        .assert_see("Chat toko")
        .assert_see(&format!("/files/{}?t={}", before_key, reloaded.track_token))
        .assert_see(&format!("/files/{}?t={}", after_key, reloaded.track_token))
        .assert_dont_see("Santoso")
        .assert_dont_see("6281234569988")
        .assert_dont_see("081234569988")
        .assert_dont_see("Km 35 No. 42");

    // Order photo authorization succeeds with ?t={track_token}, fails without or mismatched token.
    app.get(format!("/files/{}?t={}", before_key, reloaded.track_token))
        .header("host", "track-shop.localhost:8000")
        .await
        .assert_ok();
    app.get(format!("/files/{}", before_key))
        .header("host", "track-shop.localhost:8000")
        .await
        .assert_not_found();

    // Bare order code cannot access tracking data.
    app.get(format!("/t/{}", reloaded.code))
        .header("host", "track-shop.localhost:8000")
        .await
        .assert_not_found();

    // Cross-shop host with valid token returns 404.
    app.get(format!("/t/{}", reloaded.track_token))
        .header("host", format!("{}.localhost:8000", other_shop.slug))
        .await
        .assert_not_found();

    Ok(())
}
