use app::actions::orders::{self, OnlineOrderInput};
use app::models::{
    Branch, Customer, DeliveryKind, Order, OrderItem, OrderPhoto, OrderPhotoKind, OrderStatusLog, Service, Shop,
    ShopMember, ShopRole, StatusStage, User,
};
use app::services::uploads::UPLOADS_DISK;
use app::support::order_rules::price_service_quantities;
use app::support::order_status::OrderStatus;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;

async fn create_owner_shop(slug: &str, name: &str) -> laravel::Result<(User, Shop, Branch, Service, Service)> {
    let user = User::factory().create().await?;
    let shop = create!(Shop {
        slug,
        name,
        accent_color: "#16423c",
        timezone: "Asia/Jakarta",
        order_prefix: "DSH",
    })
    .await?;
    let branch = create!(Branch {
        shop: &shop,
        name: format!("{name} Pusat"),
        whatsapp: Some("6281234567890".to_owned()),
    })
    .await?;
    create!(ShopMember {
        shop: &shop,
        user: &user,
        role: ShopRole::Owner,
    })
    .await?;
    let svc1 = create!(Service {
        shop: &shop,
        name: "Deep Clean",
        price: 40_000,
        est_days: 3,
        active: true,
    })
    .await?;
    let svc2 = create!(Service {
        shop: &shop,
        name: "Unyellowing",
        price: 35_000,
        est_days: 5,
        active: true,
    })
    .await?;
    Ok((user, shop, branch, svc1, svc2))
}

#[laravel::test]
async fn incoming_orders_can_be_accepted_with_price_adjustment_or_rejected(app: Application) -> laravel::Result<()> {
    let (owner_a, shop_a, branch_a, svc1, _) = create_owner_shop("in-a", "Toko Masuk A").await?;
    let (owner_b, _, _, _, _) = create_owner_shop("in-b", "Toko Masuk B").await?;

    let priced1 = price_service_quantities(std::slice::from_ref(&svc1), &[(svc1.id, 1)]).unwrap();
    let ord1 = orders::create_online_order(
        &shop_a,
        &branch_a,
        OnlineOrderInput {
            priced: priced1,
            delivery: DeliveryKind::AntarSendiri,
            pickup_address: None,
            pickup_zone: None,
            pickup_date: None,
            pickup_slot: None,
            customer_name: "Rina Pertama".to_owned(),
            customer_phone: "6281211112222".to_owned(),
            customer_note: None,
            voucher_code: None,
        },
    )
    .await?
    .unwrap();

    let priced2 = price_service_quantities(std::slice::from_ref(&svc1), &[(svc1.id, 2)]).unwrap();
    let ord2 = orders::create_online_order(
        &shop_a,
        &branch_a,
        OnlineOrderInput {
            priced: priced2,
            delivery: DeliveryKind::AntarSendiri,
            pickup_address: None,
            pickup_zone: None,
            pickup_date: None,
            pickup_slot: None,
            customer_name: "Dodi Kedua".to_owned(),
            customer_phone: "6281233334444".to_owned(),
            customer_note: Some("Sol perlu dicek".to_owned()),
            voucher_code: None,
        },
    )
    .await?
    .unwrap();

    app.get("/order/masuk")
        .header("host", "app.localhost:8000")
        .acting_as(&owner_a)
        .await
        .assert_ok()
        .assert_see(&ord1.code)
        .assert_see(&ord2.code);

    // Cross-tenant isolation: owner_b gets 404.
    app.post(format!("/order/{}/terima", ord1.id))
        .header("host", "app.localhost:8000")
        .acting_as(&owner_b)
        .form([("change_price", "")])
        .await
        .assert_not_found();

    // A too-short reason bounces back with the Next field message and leaves the order waiting.
    app.post(format!("/order/{}/terima", ord1.id))
        .header("host", "app.localhost:8000")
        .acting_as(&owner_a)
        .form([
            ("card", ord1.id.to_string().as_str()),
            ("change_price", "true"),
            ("subtotal", "55000"),
            ("reason", "x"),
        ])
        .await
        .assert_redirect();
    assert_eq!(
        Order::find_or_fail(ord1.id).await?.status,
        OrderStatus::MenungguKonfirmasi
    );

    // Accept ord1 with price adjustment + reason.
    app.post(format!("/order/{}/terima", ord1.id))
        .header("host", "app.localhost:8000")
        .acting_as(&owner_a)
        .form([
            ("change_price", "on"),
            ("subtotal", "55000"),
            ("reason", "Tambah perawatan suede"),
        ])
        .await
        .assert_redirect_to("/order/masuk")
        .assert_session_has(
            "status",
            format!("Order {} diterima dan dipindahkan ke Order aktif.", ord1.code),
        )
        .assert_session_present("toast_links");

    let updated1 = Order::find_or_fail(ord1.id).await?;
    assert_eq!(updated1.status, OrderStatus::Diterima);
    assert_eq!(updated1.subtotal, 55_000);
    assert_eq!(updated1.total, 55_000);
    assert_eq!(updated1.price_note.as_deref(), Some("Tambah perawatan suede"));
    assert!(updated1.est_ready_date.is_some());

    // Reject ord2 with reason.
    app.post(format!("/order/{}/tolak", ord2.id))
        .header("host", "app.localhost:8000")
        .acting_as(&owner_a)
        .form([("reason", "Slot penuh minggu ini")])
        .await
        .assert_redirect_to("/order/masuk")
        .assert_session_has("status", format!("Order {} ditolak.", ord2.code));

    let updated2 = Order::find_or_fail(ord2.id).await?;
    assert_eq!(updated2.status, OrderStatus::Ditolak);

    let reject_log = OrderStatusLog::query()
        .filter(OrderStatusLog::order_id.eq(ord2.id) & OrderStatusLog::to_status.eq(OrderStatus::Ditolak))
        .first_or_fail()
        .await?;
    assert_eq!(reject_log.note.as_deref(), Some("Slot penuh minggu ini"));

    Ok(())
}

#[laravel::test]
async fn staff_walk_in_order_lookup_multi_pair_before_photo_and_starts_diterima(
    app: Application,
) -> laravel::Result<()> {
    let disk = storage::fake(UPLOADS_DISK)?;
    let (owner, shop, _branch, svc1, svc2) = create_owner_shop("walkin-shop", "Walkin Studio").await?;

    create!(Customer {
        shop: &shop,
        name: "Siti Pelanggan Lama",
        phone: "6281298765432",
    })
    .await?;

    // Customer phone lookup returns matched name for this tenant.
    let lookup = app
        .get("/customers/lookup?phone=0812-9876-5432")
        .header("host", "app.localhost:8000")
        .acting_as(&owner)
        .await;
    lookup.assert_ok();
    let json: serde_json::Value = lookup.json();
    assert_eq!(json["found"], true);
    assert_eq!(json["name"], "Siti Pelanggan Lama");

    app.get("/order/baru")
        .header("host", "app.localhost:8000")
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_see("Deep Clean")
        .assert_see("Unyellowing");

    let s1 = svc1.id.to_string();
    let s2 = svc2.id.to_string();
    let res = app
        .post("/order/baru")
        .header("host", "app.localhost:8000")
        .acting_as(&owner)
        .attach("pairs[0][photo]", Attachment::fake_image("before-pair1.png", 400, 400))
        .form([
            ("name", "Siti Pelanggan Lama"),
            ("phone", "081298765432"),
            ("note", "Ambil sore jam 5"),
            ("pairs[0][service_ids][]", s1.as_str()),
            ("pairs[0][service_ids][]", s2.as_str()),
            ("pairs[0][condition_note]", "Sol menguning ringan"),
            ("pairs[1][service_ids][]", s1.as_str()),
            ("pairs[1][condition_note]", "Tali sedikit kotor"),
        ])
        .await;

    let order = Order::query()
        .filter(Order::shop_id.eq(shop.id))
        .first_or_fail()
        .await?;
    res.assert_redirect_to("/order/baru")
        .assert_session_present("staff_order_done");

    assert_eq!(order.status, OrderStatus::Diterima);
    assert_eq!(order.subtotal, 40_000 + 35_000 + 40_000);
    assert_eq!(order.total, 115_000);
    assert_eq!(order.est_days, 5);
    assert!(order.est_ready_date.is_some());

    app.get("/order/baru")
        .header("host", "app.localhost:8000")
        .acting_as(&owner)
        .with_session(serde_json::json!({
            "staff_order_done": { "code": order.code, "total": order.total, "est_ready_label": "Sen, 7 Des" }
        }))
        .await
        .assert_ok()
        .assert_see("Order diterima")
        .assert_see(&order.code)
        .assert_see("Rp115.000")
        .assert_see("Estimasi selesai Sen, 7 Des")
        .assert_see("Input order lagi");

    let items = OrderItem::query()
        .filter(OrderItem::order_id.eq(order.id))
        .order_by(OrderItem::pair_no.asc())
        .get()
        .await?;
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].price, 75_000);
    assert_eq!(items[0].condition_note.as_deref(), Some("Sol menguning ringan"));
    assert_eq!(items[1].price, 40_000);

    let photo = OrderPhoto::query()
        .filter(OrderPhoto::order_id.eq(order.id))
        .first_or_fail()
        .await?;
    assert_eq!(photo.kind, OrderPhotoKind::Before);
    assert!(disk.exists(&photo.path).await?);

    // Order detail page renders code, items, and before photo link.
    app.get(format!("/order/{}", order.id))
        .header("host", "app.localhost:8000")
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_see(&order.code)
        .assert_see("Sol menguning ringan");

    Ok(())
}

#[laravel::test]
async fn single_and_bulk_status_transitions_update_3_orders_and_respect_disabled_stages(
    app: Application,
) -> laravel::Result<()> {
    let (owner_a, shop_a, _branch_a, svc1, _) = create_owner_shop("bulk-a", "Bulk A").await?;
    let (owner_b, _shop_b, _branch_b, _, _) = create_owner_shop("bulk-b", "Bulk B").await?;

    // Disable Dikeringkan stage.
    create!(StatusStage {
        shop: &shop_a,
        stage_key: "dikeringkan",
        active: false,
    })
    .await?;

    let mut created_ids = Vec::new();
    for i in 1..=3 {
        let s1 = svc1.id.to_string();
        let phone = format!("0812000000{i}");
        let name = format!("Pelanggan {i}");
        app.post("/order/baru")
            .header("host", "app.localhost:8000")
            .acting_as(&owner_a)
            .form([
                ("name", name.as_str()),
                ("phone", phone.as_str()),
                ("pairs[0][service_ids][]", s1.as_str()),
            ])
            .await;
    }

    let orders = Order::query()
        .filter(Order::shop_id.eq(shop_a.id))
        .order_by(Order::id.asc())
        .get()
        .await?;
    assert_eq!(orders.len(), 3);
    for o in &orders {
        created_ids.push(o.id);
    }

    // Active orders page hides disabled Dikeringkan option.
    app.get("/order")
        .header("host", "app.localhost:8000")
        .acting_as(&owner_a)
        .await
        .assert_ok()
        .assert_dont_see("value=\"dikeringkan\"");

    // Disabled stage transition fails validation cleanly.
    app.post(format!("/order/{}/status", created_ids[0]))
        .header("host", "app.localhost:8000")
        .acting_as(&owner_a)
        .form([("status", "dikeringkan")])
        .await
        .assert_redirect();
    assert_eq!(Order::find_or_fail(created_ids[0]).await?.status, OrderStatus::Diterima);

    // Single update to Dicuci succeeds.
    app.post(format!("/order/{}/status", created_ids[0]))
        .header("host", "app.localhost:8000")
        .acting_as(&owner_a)
        .form([("status", "dicuci")])
        .await
        .assert_redirect_to("/order")
        .assert_session_has("status", "1 order dipindahkan ke Dicuci.");
    assert_eq!(Order::find_or_fail(created_ids[0]).await?.status, OrderStatus::Dicuci);

    // Cross-tenant bulk probe returns 404.
    let id0 = created_ids[0].to_string();
    let id1 = created_ids[1].to_string();
    let id2 = created_ids[2].to_string();
    app.post("/order/status-bulk")
        .header("host", "app.localhost:8000")
        .acting_as(&owner_b)
        .form([
            ("order_ids[]", id0.as_str()),
            ("order_ids[]", id1.as_str()),
            ("status", "qc"),
        ])
        .await
        .assert_not_found();

    // Bulk update all 3 orders at once to Qc.
    app.post("/order/status-bulk")
        .header("host", "app.localhost:8000")
        .acting_as(&owner_a)
        .form([
            ("order_ids[]", id0.as_str()),
            ("order_ids[]", id1.as_str()),
            ("order_ids[]", id2.as_str()),
            ("status", "qc"),
        ])
        .await
        .assert_redirect_to("/order")
        .assert_session_has("status", "3 order dipindahkan ke Cek kualitas.");

    for oid in created_ids {
        let updated = Order::find_or_fail(oid).await?;
        assert_eq!(updated.status, OrderStatus::Qc);
        let qc_log = OrderStatusLog::query()
            .filter(OrderStatusLog::order_id.eq(oid) & OrderStatusLog::to_status.eq(OrderStatus::Qc))
            .first()
            .await?;
        assert!(qc_log.is_some());
    }

    // A customer-notice stage flashes a "Kirim WA" link per order, like the Next toast.
    app.post(format!("/order/{id0}/status"))
        .header("host", "app.localhost:8000")
        .acting_as(&owner_a)
        .form([("status", "siap_diambil")])
        .await
        .assert_redirect_to("/order")
        .assert_session_present("toast_links");

    Ok(())
}
