use app::actions::{orders, payments};
use app::models::{
    Branch, Customer, DeliveryKind, LoyaltyProgram, OpeningHours, Order, OrderItem, OrderSource, PayStatus,
    PaymentProof, ProofStatus, Shop, ShopMember, ShopRole, User, WaMessage, WaMessageKind, WaOptin, WaOptinStatus,
};
use app::support::order_rules::ItemServiceSnapshot;
use app::support::order_status::OrderStatus;
use app::support::tenant::ShopScope;
use app::support::wa_templates::{
    CustomerNoticeEvent, CustomerNoticeInput, STOP_FOOTER, build_manual_wa_link, summarize_order_items,
};
use laravel::db::Json;
use laravel::model::create;
use laravel::testing::prelude::*;

fn app_with_wa() -> Application {
    app::testing::configure()
        .with_envs([
            ("FONNTE_TOKEN", "primary-token-123"),
            ("FONNTE_WEBHOOK_SECRET", "bot-hook-secret"),
            ("JANJIYAN_WA_NUMBER", "081122334455"),
            ("ROOT_DOMAIN", "bebasuhan.com"),
        ])
        .create()
}

async fn setup_shop_with_order(
    is_pro: bool,
    status: OrderStatus,
    customer_phone: &str,
) -> laravel::Result<(User, Shop, Branch, Customer, Order)> {
    let user = User::factory().create().await?;
    let mut shop_factory = Shop::factory();
    if is_pro {
        shop_factory = shop_factory.pro();
    }
    let mut shop = shop_factory
        .state(|s, _| s.opening_hours(Some(OpeningHours::default_daily())))
        .create()
        .await?;
    let _ = &mut shop;

    create!(ShopMember {
        shop: &shop,
        user: &user,
        role: ShopRole::Owner,
    })
    .await?;

    let branch = create!(Branch {
        shop: &shop,
        name: "Cabang Pusat",
        address: Some("Jl. Ambulung No. 10".to_owned()),
        whatsapp: Some("6281299990000".to_owned()),
    })
    .await?;

    let customer = create!(Customer {
        shop: &shop,
        name: "Dina Kartika",
        phone: customer_phone,
    })
    .await?;

    let order = create!(Order {
        shop: &shop,
        branch: &branch,
        customer: &customer,
        code: format!("TST-{:06}", (user.id * 7919 + shop.id * 101) % 900_000 + 100_000),
        track_token: format!("tok_{:018}", user.id * 997 + shop.id * 31),
        source: OrderSource::Online,
        status,
        delivery: DeliveryKind::AntarSendiri,
        subtotal: 45_000,
        total: 45_000,
        est_days: 3,
    })
    .await?;

    create!(OrderItem {
        shop: &shop,
        order: &order,
        pair_no: 1,
        services: Json(vec![ItemServiceSnapshot {
            service_id: 1,
            name: "Deep Clean".to_owned(),
            price: 45_000,
            est_days: 3,
        }]),
        price: 45_000,
    })
    .await?;

    Ok((user, shop, branch, customer, order))
}

#[laravel::test(app = app_with_wa)]
async fn track_and_receipt_show_opt_in_cta_only_for_pro_shops(app: Application) -> laravel::Result<()> {
    let (_, pro_shop, _, pro_cust, pro_order) =
        setup_shop_with_order(true, OrderStatus::Diterima, "6281234567890").await?;
    let (_, free_shop, _, _, free_order) = setup_shop_with_order(false, OrderStatus::Diterima, "6281234567891").await?;

    let pro_host = format!("{}.localhost", pro_shop.slug);
    let expected_href = format!("https://wa.me/6281122334455?text=cek%20{}", pro_order.code);

    app.get(format!("/t/{}", pro_order.track_token))
        .header("host", &pro_host)
        .await
        .assert_ok()
        .assert_see("Aktifkan notif WA")
        .assert_see(&expected_href);

    app.get(format!("/t/{}/nota", pro_order.track_token))
        .header("host", &pro_host)
        .await
        .assert_ok()
        .assert_see("Aktifkan notif WA")
        .assert_see(&expected_href);

    // Once customer opts in, track page shows active badge instead of CTA button.
    create!(WaOptin {
        shop: &pro_shop,
        phone: &pro_cust.phone,
        status: WaOptinStatus::Aktif,
        source_order_id: Some(pro_order.id),
        updated_at: laravel::now(),
    })
    .await?;

    app.get(format!("/t/{}", pro_order.track_token))
        .header("host", &pro_host)
        .await
        .assert_ok()
        .assert_see("Notif WA aktif")
        .assert_dont_see("Aktifkan notif WA");

    // Free shops NEVER show "Aktifkan notif WA" on track or public receipt.
    let free_host = format!("{}.localhost", free_shop.slug);
    app.get(format!("/t/{}", free_order.track_token))
        .header("host", &free_host)
        .await
        .assert_ok()
        .assert_see("Chat toko")
        .assert_dont_see("Aktifkan notif WA");

    app.get(format!("/t/{}/nota", free_order.track_token))
        .header("host", &free_host)
        .await
        .assert_ok()
        .assert_dont_see("Aktifkan notif WA");

    Ok(())
}

#[laravel::test(app = app_with_wa)]
async fn pro_automatic_status_notices_require_active_opt_in_and_never_fire_for_free(
    app: Application,
) -> laravel::Result<()> {
    let (pro_user, pro_shop, _, pro_cust, pro_order) =
        setup_shop_with_order(true, OrderStatus::MenungguKonfirmasi, "6281234567001").await?;
    let (free_user, free_shop, _, free_cust, free_order) =
        setup_shop_with_order(false, OrderStatus::MenungguKonfirmasi, "6281234567002").await?;

    // Customer opts in at Pro shop via webhook `cek <code>`.
    app.post("/api/webhooks/fonnte")
        .header("x-fonnte-secret", "bot-hook-secret")
        .json(json!({
            "id": "c2-optin-1",
            "sender": &pro_cust.phone,
            "message": format!("cek {}", pro_order.code)
        }))
        .await
        .assert_ok()
        .assert_json(json!({ "action": "cek_pro_optin" }));

    // Even if a wa_optins row existed for a Free shop, C2 notices must never fire for Free shops.
    create!(WaOptin {
        shop: &free_shop,
        phone: &free_cust.phone,
        status: WaOptinStatus::Aktif,
        source_order_id: Some(free_order.id),
        updated_at: laravel::now(),
    })
    .await?;

    let pro_scope = ShopScope::resolve(&pro_user, Some(pro_shop.id)).await?.unwrap();
    let free_scope = ShopScope::resolve(&free_user, Some(free_shop.id)).await?.unwrap();

    // 1. Accept order -> diterima notice for Pro only.
    assert!(orders::accept_order(&pro_scope, pro_order.id, None).await?);
    assert!(orders::accept_order(&free_scope, free_order.id, None).await?);

    // 2. Payment proof confirmed -> lunas notice for Pro.
    create!(PaymentProof {
        shop: &pro_shop,
        order: &pro_order,
        path: "proof/c2testproof001.webp",
        status: ProofStatus::Menunggu,
        created_at: laravel::now(),
    })
    .await?;
    let mut locked_pro = Order::find_or_fail(pro_order.id).await?;
    laravel::model::update!(locked_pro {
        pay_status: PayStatus::MenungguVerifikasi,
    })
    .await?;
    payments::confirm_payment_proof(&pro_scope, pro_order.id).await?;

    // 3. Status updates -> siap_diambil & selesai notices for Pro.
    assert_eq!(
        orders::update_order_statuses(&pro_scope, &[pro_order.id], OrderStatus::SiapDiambil)
            .await?
            .unwrap(),
        1
    );
    assert_eq!(
        orders::update_order_statuses(&pro_scope, &[pro_order.id], OrderStatus::Selesai)
            .await?
            .unwrap(),
        1
    );

    // Also test cash payment path on a 2nd opted-in Pro order.
    let cash_order = create!(Order {
        shop: &pro_shop,
        branch_id: pro_order.branch_id,
        customer: &pro_cust,
        code: "TST-CASH99",
        track_token: "tok_cash99999999999999",
        source: OrderSource::Toko,
        status: OrderStatus::Diterima,
        delivery: DeliveryKind::AntarSendiri,
        subtotal: 30_000,
        total: 30_000,
    })
    .await?;
    payments::confirm_cash_payment(&pro_scope, cash_order.id).await?;

    let pro_notices = WaMessage::query()
        .filter(WaMessage::shop_id.eq(Some(pro_shop.id)) & WaMessage::kind.eq(WaMessageKind::OrderNotice))
        .order_by(WaMessage::id.asc())
        .get()
        .await?;
    assert_eq!(pro_notices.len(), 5);
    assert!(pro_notices[0].body.contains("sudah diterima"));
    assert!(pro_notices[1].body.contains("sudah lunas"));
    assert!(pro_notices[2].body.contains("siap diambil"));
    assert!(pro_notices[3].body.contains("sudah selesai"));
    assert!(pro_notices[4].body.contains("sudah lunas"));
    for n in &pro_notices {
        assert!(n.body.contains("https://"));
        assert!(n.body.contains(STOP_FOOTER));
    }

    let free_notices = WaMessage::query()
        .filter(WaMessage::shop_id.eq(Some(free_shop.id)) & WaMessage::kind.eq(WaMessageKind::OrderNotice))
        .count()
        .await?;
    assert_eq!(free_notices, 0);

    // STOP revokes opt-in so subsequent status change queues nothing.
    app.post("/api/webhooks/fonnte")
        .header("x-fonnte-secret", "bot-hook-secret")
        .json(json!({
            "id": "c2-stop-1",
            "sender": &pro_cust.phone,
            "message": "STOP"
        }))
        .await
        .assert_ok()
        .assert_json(json!({ "action": "optin_stop" }));

    assert_eq!(
        orders::update_order_statuses(&pro_scope, &[cash_order.id], OrderStatus::SiapDiambil)
            .await?
            .unwrap(),
        1
    );
    let count_after_stop = WaMessage::query()
        .filter(WaMessage::shop_id.eq(Some(pro_shop.id)) & WaMessage::kind.eq(WaMessageKind::OrderNotice))
        .count()
        .await?;
    assert_eq!(count_after_stop, 5);

    // MULAI re-activates opt-in so subsequent status change resumes.
    app.post("/api/webhooks/fonnte")
        .header("x-fonnte-secret", "bot-hook-secret")
        .json(json!({
            "id": "c2-mulai-1",
            "sender": &pro_cust.phone,
            "message": "MULAI"
        }))
        .await
        .assert_ok()
        .assert_json(json!({ "action": "optin_resume" }));

    assert_eq!(
        orders::update_order_statuses(&pro_scope, &[cash_order.id], OrderStatus::Selesai)
            .await?
            .unwrap(),
        1
    );
    let count_after_mulai = WaMessage::query()
        .filter(WaMessage::shop_id.eq(Some(pro_shop.id)) & WaMessage::kind.eq(WaMessageKind::OrderNotice))
        .count()
        .await?;
    assert_eq!(count_after_mulai, 6);

    Ok(())
}

#[laravel::test(app = app_with_wa)]
async fn bot_commands_enforce_privacy_free_gating_and_cek_rate_limit(app: Application) -> laravel::Result<()> {
    let (_, pro_shop, _, pro_cust, pro_order) =
        setup_shop_with_order(true, OrderStatus::SiapDiambil, "6281234567111").await?;
    let (_, free_shop, _, free_cust, free_order) =
        setup_shop_with_order(false, OrderStatus::Dicuci, "6281234567222").await?;

    // 1. Cross-phone cek NEVER exposes name, total, or track link.
    app.post("/api/webhooks/fonnte")
        .header("x-fonnte-secret", "bot-hook-secret")
        .json(json!({
            "id": "bot-other-1",
            "sender": "6281999999999",
            "message": format!("cek {}", pro_order.code)
        }))
        .await
        .assert_ok()
        .assert_json(json!({ "action": "cek_other_phone" }));

    let other_reply = WaMessage::query()
        .filter(WaMessage::to_phone.eq("6281999999999") & WaMessage::kind.eq(WaMessageKind::BotReply))
        .first()
        .await?
        .expect("reply sent");
    assert!(other_reply.body.contains("Siap diambil"));
    assert!(!other_reply.body.contains(&pro_order.track_token));
    assert!(!other_reply.body.contains("Dina"));
    assert!(!other_reply.body.contains("45.000"));
    app.assert_database_missing("wa_optins", json!({ "phone": "6281999999999" }))
        .await;

    // 2. Free shop matching-phone cek sends track link WITHOUT creating opt-in.
    app.post("/api/webhooks/fonnte")
        .header("x-fonnte-secret", "bot-hook-secret")
        .json(json!({
            "id": "bot-free-cek-1",
            "sender": &free_cust.phone,
            "message": format!("cek {}", free_order.code)
        }))
        .await
        .assert_ok()
        .assert_json(json!({ "action": "cek_gratis_no_optin" }));
    app.assert_database_missing("wa_optins", json!({ "shop_id": free_shop.id }))
        .await;

    // 3. Free shop keyword commands (harga/jam/toko/help) redirect to shop WA instead of Pro bot.
    app.post("/api/webhooks/fonnte")
        .header("x-fonnte-secret", "bot-hook-secret")
        .json(json!({
            "id": "bot-free-harga-1",
            "sender": &free_cust.phone,
            "message": "harga"
        }))
        .await
        .assert_ok()
        .assert_json(json!({ "action": "bot_harga_gratis" }));

    // 4. Pro shop commands: harga, jam, toko, fallback help.
    for (idx, (msg_text, expected_action, expected_snippet)) in [
        ("harga", "bot_harga", "Katalog dan harga"),
        ("jam", "bot_jam", "Senin: 09:00-18:00"),
        ("toko", "bot_toko", "https://wa.me/6281299990000"),
        ("halo min", "bot_help", "Perintah yang tersedia:"),
    ]
    .into_iter()
    .enumerate()
    {
        app.post("/api/webhooks/fonnte")
            .header("x-fonnte-secret", "bot-hook-secret")
            .json(json!({
                "id": format!("bot-pro-cmd-{idx}"),
                "sender": &pro_cust.phone,
                "message": msg_text
            }))
            .await
            .assert_ok()
            .assert_json(json!({ "action": expected_action }));

        let latest = WaMessage::query()
            .filter(WaMessage::shop_id.eq(Some(pro_shop.id)) & WaMessage::to_phone.eq(&pro_cust.phone))
            .order_by(WaMessage::id.desc())
            .first()
            .await?
            .expect("bot reply exists");
        assert!(latest.body.contains(expected_snippet));
    }

    // 5. Rate limit: 10 `cek` per phone per hour; 11th is rate-limited until +61 minutes.
    for i in 0..10 {
        app.post("/api/webhooks/fonnte")
            .header("x-fonnte-secret", "bot-hook-secret")
            .json(json!({
                "id": format!("bot-rl-{i}"),
                "sender": &pro_cust.phone,
                "message": format!("cek {}", pro_order.code)
            }))
            .await
            .assert_ok()
            .assert_json(json!({ "action": "cek_pro_optin" }));
    }

    app.post("/api/webhooks/fonnte")
        .header("x-fonnte-secret", "bot-hook-secret")
        .json(json!({
            "id": "bot-rl-11",
            "sender": &pro_cust.phone,
            "message": format!("cek {}", pro_order.code)
        }))
        .await
        .assert_ok()
        .assert_json(json!({ "action": "cek_rate_limited" }));

    app.travel(61.minutes());
    app.post("/api/webhooks/fonnte")
        .header("x-fonnte-secret", "bot-hook-secret")
        .json(json!({
            "id": "bot-rl-after-travel",
            "sender": &pro_cust.phone,
            "message": format!("cek {}", pro_order.code)
        }))
        .await
        .assert_ok()
        .assert_json(json!({ "action": "cek_pro_optin" }));

    Ok(())
}

#[laravel::test(app = app_with_wa)]
async fn free_shop_dashboard_uses_manual_wa_me_buttons_without_stop_footer(app: Application) -> laravel::Result<()> {
    let (user, free_shop, _, customer, order) =
        setup_shop_with_order(false, OrderStatus::SiapDiambil, "6281234567333").await?;

    let items = OrderItem::query()
        .filter(OrderItem::order_id.eq(order.id))
        .get()
        .await?;
    let summary = summarize_order_items(&items);
    let link = build_manual_wa_link(
        &customer.phone,
        &CustomerNoticeInput {
            event: CustomerNoticeEvent::SiapDiambil,
            shop_name: &free_shop.name,
            shop_slug: &free_shop.slug,
            customer_name: &customer.name,
            order_code: &order.code,
            track_token: &order.track_token,
            items_summary: &summary,
            total: order.total,
            pay_status: order.pay_status,
            est_ready_date: order.est_ready_date,
            include_stop_footer: true,
        },
        &Default::default(),
    );
    assert!(link.starts_with("https://wa.me/6281234567333?text="));
    assert!(!link.contains("STOP"));

    app.get("/order")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_see("Kirim WA")
        .assert_see("https://wa.me/6281234567333?text=");

    Ok(())
}

#[laravel::test(app = app_with_wa)]
async fn notice_that_earns_a_stamp_reports_the_stamp_count(app: Application) -> laravel::Result<()> {
    let (user, shop, branch, customer, order) =
        setup_shop_with_order(true, OrderStatus::Dicuci, "6281234567555").await?;
    app.post("/api/webhooks/fonnte")
        .header("x-fonnte-secret", "bot-hook-secret")
        .json(json!({ "id": "stamp-optin", "sender": &customer.phone, "message": format!("cek {}", order.code) }))
        .await
        .assert_ok()
        .assert_json(json!({ "action": "cek_pro_optin" }));
    create!(LoyaltyProgram {
        shop: &shop,
        active: true,
        target_stamps: 10,
        card_title: "Kartu Setia".to_owned(),
    })
    .await?;
    let scope = ShopScope::resolve(&user, Some(shop.id)).await?.unwrap();

    // Paid first, finished later: only the Selesai notice earns the stamp.
    payments::confirm_cash_payment(&scope, order.id).await?;
    assert_eq!(
        orders::update_order_statuses(&scope, &[order.id], OrderStatus::SiapDiambil)
            .await?
            .unwrap(),
        1
    );
    assert_eq!(
        orders::update_order_statuses(&scope, &[order.id], OrderStatus::Selesai)
            .await?
            .unwrap(),
        1
    );

    // Finished first, paid later: only the Lunas notice earns the stamp.
    let second = create!(Order {
        shop: &shop,
        branch: &branch,
        customer: &customer,
        code: "TST-STAMP2",
        track_token: "tok_stamp2222222222222",
        source: OrderSource::Toko,
        status: OrderStatus::SiapDiambil,
        delivery: DeliveryKind::AntarSendiri,
        subtotal: 30_000,
        total: 30_000,
    })
    .await?;
    create!(OrderItem {
        shop: &shop,
        order: &second,
        pair_no: 1,
        services: Json(vec![ItemServiceSnapshot {
            service_id: 1,
            name: "Fast Clean".to_owned(),
            price: 30_000,
            est_days: 1,
        }]),
        price: 30_000,
    })
    .await?;
    assert_eq!(
        orders::update_order_statuses(&scope, &[second.id], OrderStatus::Selesai)
            .await?
            .unwrap(),
        1
    );
    payments::confirm_cash_payment(&scope, second.id).await?;

    let notices: Vec<String> = WaMessage::query()
        .filter(WaMessage::shop_id.eq(Some(shop.id)) & WaMessage::kind.eq(WaMessageKind::OrderNotice))
        .order_by(WaMessage::id.asc())
        .get()
        .await?
        .into_iter()
        .map(|m| m.body)
        .collect();
    let with_stamp: Vec<&String> = notices.iter().filter(|b| b.contains("Kartu stempel kamu")).collect();
    assert_eq!(with_stamp.len(), 2, "{notices:#?}");
    assert!(with_stamp[0].contains("sudah selesai") && with_stamp[0].contains("1/10"));
    assert!(with_stamp[1].contains("sudah lunas") && with_stamp[1].contains("2/10"));
    for body in with_stamp {
        assert!(body.ends_with(STOP_FOOTER));
    }

    Ok(())
}
