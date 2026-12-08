use app::actions::orders::{self, OnlineOrderInput};
use app::models::{
    Branch, Customer, DeliveryKind, OpeningHours, Order, OrderSource, PayStatus, Plan, Service, Shop, ShopMember,
    ShopRole, User,
};
use app::support::order_rules::price_service_quantities;
use app::support::order_status::OrderStatus;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

#[laravel::test]
async fn dashboard_shell_badges_home_metrics_owner_vs_staff_and_tabs(app: Application) -> laravel::Result<()> {
    let mut owner = User::factory().create().await?;
    update!(owner { name: "Budi Santoso" }).await?;

    let mut staff = User::factory().create().await?;
    update!(staff { name: "Siti Karyawan" }).await?;

    let shop = create!(Shop {
        slug: "dash-shell-test",
        name: "Dash Shell Clean",
        accent_color: "#141414",
        timezone: "Asia/Jakarta",
        order_prefix: "DST",
        plan: Plan::Pro,
    })
    .await?;

    create!(ShopMember {
        shop: &shop,
        user: &owner,
        role: ShopRole::Owner,
    })
    .await?;
    create!(ShopMember {
        shop: &shop,
        user: &staff,
        role: ShopRole::Staf,
    })
    .await?;

    let branch = create!(Branch {
        shop: &shop,
        name: "Pusat",
        whatsapp: Some("6281111111111".to_owned()),
    })
    .await?;

    let svc = create!(Service {
        shop: &shop,
        name: "Deep Clean",
        price: 50_000,
        est_days: 3,
        sort_order: 0,
    })
    .await?;

    // 1. Online waiting order (Rp50.000)
    let priced_wait = price_service_quantities(std::slice::from_ref(&svc), &[(svc.id, 1)]).unwrap();
    let waiting_order = orders::create_online_order(
        &shop,
        &branch,
        OnlineOrderInput {
            priced: priced_wait,
            delivery: DeliveryKind::AntarSendiri,
            pickup_address: None,
            pickup_zone: None,
            pickup_date: None,
            pickup_slot: None,
            customer_name: "Andi Online".to_owned(),
            customer_phone: "6281210101010".to_owned(),
            customer_note: None,
            voucher_code: None,
        },
    )
    .await?
    .unwrap();

    // 2. Paid order today (Rp85.000) -> contributes to Omzet lunas hari ini
    let now: Timestamp = laravel::now().into();
    let cust_paid = create!(Customer {
        shop: &shop,
        name: "Rina Lunas",
        phone: "6281220202020",
    })
    .await?;
    let _paid_order = create!(Order {
        shop: &shop,
        branch: &branch,
        customer: &cust_paid,
        code: "DST-PD01",
        track_token: "dstpdtrack12345678901",
        source: OrderSource::Toko,
        status: OrderStatus::Dicuci,
        pay_status: PayStatus::Lunas,
        paid_at: Some(now),
        delivery: DeliveryKind::AntarSendiri,
        subtotal: 85_000,
        pickup_fee: 0,
        total: 85_000,
        est_days: 3,
    })
    .await?;

    // 3. Ready order waiting payment proof verification
    let cust_proof = create!(Customer {
        shop: &shop,
        name: "Dewi Bukti",
        phone: "6281230303030",
    })
    .await?;
    let ready_proof_order = create!(Order {
        shop: &shop,
        branch: &branch,
        customer: &cust_proof,
        code: "DST-RDY1",
        track_token: "dstrdytrack1234567890",
        source: OrderSource::Online,
        status: OrderStatus::SiapDiambil,
        pay_status: PayStatus::MenungguVerifikasi,
        delivery: DeliveryKind::Pickup,
        subtotal: 50_000,
        pickup_fee: 0,
        total: 50_000,
        est_days: 3,
    })
    .await?;

    // Owner view on Beranda (/)
    app.get("/")
        .header("host", "app.localhost:8000")
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_see("Halo, Budi")
        .assert_see("Omzet lunas hari ini")
        .assert_see("Rp85.000")
        .assert_see("1 order sudah lunas hari ini")
        .assert_see("Perlu ditindak sekarang")
        .assert_see("1 bukti bayar perlu dicek")
        .assert_see("Order masuk (1)")
        .assert_see(&waiting_order.code)
        .assert_see("Andi Online")
        .assert_see("Lengkapi pengaturan toko")
        .assert_see("2 dari 6 selesai")
        .assert_see("Pengaturan toko")
        .assert_see("Pengaturan")
        .assert_see("data-dash-menu-open")
        .assert_see("data-dash-menu-dialog");

    // Staff view on Beranda (/): revenue & owner settings must NOT appear
    app.get("/")
        .header("host", "app.localhost:8000")
        .acting_as(&staff)
        .await
        .assert_ok()
        .assert_see("Halo, Siti")
        .assert_dont_see("Omzet lunas hari ini")
        .assert_dont_see("Rp85.000")
        .assert_dont_see("Lengkapi pengaturan toko")
        .assert_dont_see("Pengaturan toko")
        .assert_see("1 bukti bayar perlu dicek")
        .assert_see(&waiting_order.code);

    // Quick tabs & chrome badges across /order, /order/masuk, /order/selesai, /pembayaran
    app.get("/order")
        .header("host", "app.localhost:8000")
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_see(&ready_proof_order.code)
        .assert_see("Order masuk")
        .assert_see("Konfirmasi bayar");

    app.get("/order/masuk")
        .header("host", "app.localhost:8000")
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_see(&waiting_order.code);

    app.get("/order/selesai")
        .header("host", "app.localhost:8000")
        .acting_as(&owner)
        .await
        .assert_ok();

    app.get("/pembayaran")
        .header("host", "app.localhost:8000")
        .acting_as(&owner)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn setup_checklist_hides_when_complete_and_empty_queue_state_renders(app: Application) -> laravel::Result<()> {
    let mut owner = User::factory().create().await?;
    update!(owner { name: "Nadia Lengkap" }).await?;

    let shop = create!(Shop {
        slug: "dash-complete-test",
        name: "Dash Complete",
        accent_color: "#141414",
        timezone: "Asia/Jakarta",
        order_prefix: "DCT",
        plan: Plan::Pro,
        opening_hours: Some(OpeningHours::default_daily()),
        qris_static: Some("00020101021126570011ID.CO.BRI.WWW".to_owned()),
        google_place_id: Some("ChIJ123456".to_owned()),
        owner_wa_phone: Some("6281234567890".to_owned()),
    })
    .await?;

    create!(ShopMember {
        shop: &shop,
        user: &owner,
        role: ShopRole::Owner,
    })
    .await?;
    create!(Branch {
        shop: &shop,
        name: "Pusat",
    })
    .await?;
    create!(Service {
        shop: &shop,
        name: "Cuci Kilat",
        price: 40_000,
        est_days: 1,
        sort_order: 0,
    })
    .await?;

    app.get("/")
        .header("host", "app.localhost:8000")
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_see("Semua antrean sudah beres")
        .assert_see("Rp0")
        .assert_dont_see("Lengkapi pengaturan toko");

    Ok(())
}
