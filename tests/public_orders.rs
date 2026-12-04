use app::models::{Branch, Order, OrderItem, PickupZone, Plan, Service, Shop, Voucher, VoucherRedemption, VoucherType};
use app::support::format::{add_days, today_in};
use app::support::order_status::OrderStatus;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn seed_orderable_shop(plan: Plan) -> laravel::Result<(Shop, Branch, Service, PickupZone)> {
    let slug = if plan == Plan::Pro { "order-pro" } else { "order-gratis" };
    let shop = create!(Shop {
        slug,
        name: "Order Test Shop",
        accent_color: "#16423c",
        timezone: "Asia/Makassar",
        order_prefix: "ORD",
        plan,
    })
    .await?;
    let branch = create!(Branch {
        shop: &shop,
        name: "Pusat",
        whatsapp: Some("6281234567890".to_owned()),
    })
    .await?;
    let service = create!(Service {
        shop: &shop,
        name: "Deep Clean",
        price: 40_000,
        est_days: 4,
        active: true,
    })
    .await?;
    let zone = create!(PickupZone {
        shop: &shop,
        name: "Banjarbaru Kota",
        fee: 12_000,
        active: true,
    })
    .await?;
    Ok((shop, branch, service, zone))
}

#[laravel::test]
async fn online_order_recalculates_prices_on_server_and_ignores_client_tampering(
    app: Application,
) -> laravel::Result<()> {
    let (shop, _branch, service, zone) = seed_orderable_shop(Plan::Pro).await?;
    let voucher = create!(Voucher {
        shop: &shop,
        code: "HEMAT10",
        kind: VoucherType::Persen,
        value: 10,
        active: true,
    })
    .await?;

    // Storefront order page shows service & zone.
    app.get(format!("/pesan?layanan={}", service.id))
        .header("host", "order-pro.localhost:8000")
        .await
        .assert_ok()
        .assert_see("Deep Clean")
        .assert_see("Banjarbaru Kota");

    let pickup_date = add_days(today_in(&shop.timezone), 1).to_string();
    let qty_key = format!("quantities[{}]", service.id);
    let zone_id_str = zone.id.to_string();

    // Submit with tampered price/total/discount/pickup_fee fields — server must ignore them!
    let response = app
        .post("/pesan")
        .header("host", "order-pro.localhost:8000")
        .form([
            (qty_key.as_str(), "2"),
            ("delivery", "pickup"),
            ("pickup_address", "Jl. Ambulung No. 12 Banjarbaru Selatan"),
            ("pickup_zone_id", zone_id_str.as_str()),
            ("pickup_date", pickup_date.as_str()),
            ("pickup_slot", "09:00-12:00"),
            ("name", "Budi Santoso"),
            ("phone", "0812-3456-7890"),
            ("voucher_code", "hemat10"),
            ("subtotal", "1"),
            ("pickup_fee", "0"),
            ("discount", "999999"),
            ("total", "1"),
        ])
        .await;

    response.assert_redirect();

    let order = Order::query()
        .with(Order::customer)
        .filter(Order::shop_id.eq(shop.id))
        .first_or_fail()
        .await?;

    // 2 pairs * 40_000 = 80_000 subtotal; 10% discount = 8_000; pickup = 12_000 -> total = 84_000.
    assert_eq!(order.status, OrderStatus::MenungguKonfirmasi);
    assert_eq!(order.subtotal, 80_000);
    assert_eq!(order.discount, 8_000);
    assert_eq!(order.pickup_fee, 12_000);
    assert_eq!(order.total, 84_000);
    assert_eq!(order.voucher_id, Some(voucher.id));
    assert_eq!(order.customer.phone, "6281234567890");
    assert_eq!(order.items().count().await?, 2);
    assert_eq!(
        OrderItem::query()
            .filter(OrderItem::order_id.eq(order.id))
            .count()
            .await?,
        2
    );
    assert_eq!(
        VoucherRedemption::query()
            .filter(VoucherRedemption::order_id.eq(order.id))
            .count()
            .await?,
        1
    );

    Ok(())
}

#[laravel::test]
async fn pickup_without_address_and_invalid_wa_are_rejected(app: Application) -> laravel::Result<()> {
    let (_shop, _branch, service, zone) = seed_orderable_shop(Plan::Gratis).await?;
    let qty_key = format!("quantities[{}]", service.id);
    let zone_id_str = zone.id.to_string();
    let pickup_date = add_days(today_in("Asia/Makassar"), 1).to_string();

    app.post("/pesan")
        .from("/pesan")
        .header("host", "order-gratis.localhost:8000")
        .form([
            (qty_key.as_str(), "1"),
            ("delivery", "pickup"),
            ("pickup_address", ""),
            ("pickup_zone_id", zone_id_str.as_str()),
            ("pickup_date", pickup_date.as_str()),
            ("pickup_slot", "09:00-12:00"),
            ("name", "Budi"),
            ("phone", "12345"),
        ])
        .await
        .assert_redirect_back_with_errors(&["pickup_address", "phone"]);

    Ok(())
}

#[laravel::test]
async fn sixth_online_order_from_same_wa_in_one_hour_is_rate_limited(app: Application) -> laravel::Result<()> {
    let (_shop, _branch, service, _zone) = seed_orderable_shop(Plan::Gratis).await?;
    let qty_key = format!("quantities[{}]", service.id);

    for i in 1..=5 {
        app.post("/pesan")
            .header("host", "order-gratis.localhost:8000")
            .form([
                (qty_key.as_str(), "1"),
                ("delivery", "antar_sendiri"),
                ("name", &format!("Pelanggan {i}")),
                ("phone", "081999888777"),
            ])
            .await
            .assert_redirect();
    }

    // 6th order within 1 hour hits 429 Too Many Requests.
    app.post("/pesan")
        .header("host", "order-gratis.localhost:8000")
        .form([
            (qty_key.as_str(), "1"),
            ("delivery", "antar_sendiri"),
            ("name", "Pelanggan 6"),
            ("phone", "6281999888777"),
        ])
        .await
        .assert_too_many_requests();

    // After 61 minutes, order is allowed again.
    app.travel(61.minutes());
    app.post("/pesan")
        .header("host", "order-gratis.localhost:8000")
        .form([
            (qty_key.as_str(), "1"),
            ("delivery", "antar_sendiri"),
            ("name", "Pelanggan 6"),
            ("phone", "081999888777"),
        ])
        .await
        .assert_redirect();

    Ok(())
}
