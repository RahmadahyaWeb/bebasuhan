use app::actions::wa_owner::{self, OwnerProEvent};
use app::models::{Branch, Customer, Order, Plan, Service, Shop, WaMessage, WaMessageKind};
use app::support::owner_wa;
use laravel::http::client::Attachment;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

fn app_with_webhook_secret() -> Application {
    app::testing::configure()
        .with_env("FONNTE_WEBHOOK_SECRET", "owner-hook-secret")
        .create()
}

#[laravel::test(app = app_with_webhook_secret)]
async fn daftar_command_binds_owner_wa_phone_single_use_for_free_and_pro(app: Application) -> laravel::Result<()> {
    let mut free_shop = Shop::factory().create().await?;
    assert_eq!(free_shop.plan, Plan::Gratis);

    let code = owner_wa::ensure_owner_wa_code(&mut free_shop).await?;

    app.post("/api/webhooks/fonnte")
        .header("x-fonnte-secret", "owner-hook-secret")
        .json(json!({
            "id": "daftar-ok-1",
            "sender": "0812-1111-2222",
            "message": format!("DAFTar {code}")
        }))
        .await
        .assert_ok()
        .assert_json(json!({
            "ok": true,
            "action": "owner_optin_ok"
        }));

    let reloaded = Shop::find_or_fail(free_shop.id).await?;
    assert_eq!(reloaded.owner_wa_phone.as_deref(), Some("6281211112222"));
    assert!(reloaded.owner_wa_code.is_none());
    assert!(reloaded.owner_wa_code_expires_at.is_none());

    app.assert_database_has(
        "wa_messages",
        json!({
            "shop_id": free_shop.id,
            "to_phone": "6281211112222",
            "kind": "bot_reply"
        }),
    )
    .await;

    // Reusing the cleared code must not succeed.
    app.post("/api/webhooks/fonnte")
        .header("x-fonnte-secret", "owner-hook-secret")
        .json(json!({
            "id": "daftar-reuse-2",
            "sender": "0813-9999-0000",
            "message": format!("daftar {code}")
        }))
        .await
        .assert_ok()
        .assert_json(json!({
            "ok": true,
            "action": "owner_optin_not_found"
        }));

    let still_original = Shop::find_or_fail(free_shop.id).await?;
    assert_eq!(still_original.owner_wa_phone.as_deref(), Some("6281211112222"));

    Ok(())
}

#[laravel::test(app = app_with_webhook_secret)]
async fn expired_daftar_code_is_rejected_without_binding_owner(app: Application) -> laravel::Result<()> {
    let mut shop = Shop::factory().pro().create().await?;
    let code = owner_wa::ensure_owner_wa_code(&mut shop).await?;

    app.travel(25.hours());

    app.post("/api/webhooks/fonnte")
        .header("x-fonnte-secret", "owner-hook-secret")
        .json(json!({
            "id": "daftar-expired-1",
            "sender": "6281234567890",
            "message": format!("daftar {code}")
        }))
        .await
        .assert_ok()
        .assert_json(json!({
            "ok": true,
            "action": "owner_optin_expired"
        }));

    let reloaded = Shop::find_or_fail(shop.id).await?;
    assert!(reloaded.owner_wa_phone.is_none());

    Ok(())
}

#[laravel::test]
async fn new_online_order_and_payment_proof_queue_owner_notices(app: Application) -> laravel::Result<()> {
    let mut shop = Shop::factory().create().await?;
    update!(shop {
        owner_wa_phone: Some("6281199887766".to_owned()),
    })
    .await?;

    let _branch = create!(Branch {
        shop: &shop,
        name: "Cabang Utama",
        whatsapp: Some("6281234567890"),
    })
    .await?;

    let svc = create!(Service {
        shop: &shop,
        name: "Deep Clean",
        price: 45_000,
        est_days: 3,
    })
    .await?;

    // Customer submits online order via storefront host.
    let shop_host = format!("{}.localhost", shop.slug);
    let svc_field = format!("quantities[{}]", svc.id);
    let res = app
        .post("/pesan")
        .header("host", &shop_host)
        .form([
            (svc_field.as_str(), "2"),
            ("delivery", "antar_sendiri"),
            ("name", "Budi Santoso"),
            ("phone", "081222333444"),
        ])
        .await;
    res.assert_redirect();

    let order = Order::query()
        .filter(Order::shop_id.eq(shop.id))
        .first()
        .await?
        .expect("online order created");

    let order_notices = WaMessage::query()
        .filter(
            WaMessage::shop_id.eq(Some(shop.id))
                & WaMessage::order_id.eq(Some(order.id))
                & WaMessage::kind.eq(WaMessageKind::OwnerNotice),
        )
        .get()
        .await?;
    assert_eq!(order_notices.len(), 1);
    assert_eq!(order_notices[0].to_phone, "6281199887766");
    assert!(order_notices[0].body.contains(&order.code));
    assert!(order_notices[0].body.contains("Budi Santoso"));
    assert!(order_notices[0].body.contains("Rp90.000"));

    // Customer uploads payment proof on /t/{token}/bukti.
    app.post(format!("/t/{}/bukti", order.track_token))
        .header("host", &shop_host)
        .attach("proof", Attachment::fake_image("bukti.png", 320, 320))
        .await
        .assert_redirect();

    let all_notices = WaMessage::query()
        .filter(
            WaMessage::shop_id.eq(Some(shop.id))
                & WaMessage::order_id.eq(Some(order.id))
                & WaMessage::kind.eq(WaMessageKind::OwnerNotice),
        )
        .order_by(WaMessage::id.asc())
        .get()
        .await?;
    assert_eq!(all_notices.len(), 2);
    assert!(all_notices[1].body.contains("Bukti bayar masuk"));
    assert!(all_notices[1].body.contains("Rp90.000"));

    Ok(())
}

#[laravel::test]
async fn owner_warranty_and_pro_expiry_helpers_queue_notices(_app: Application) -> laravel::Result<()> {
    let mut shop = Shop::factory().pro().create().await?;
    update!(shop {
        owner_wa_phone: Some("628111000222".to_owned()),
    })
    .await?;
    let branch = Branch::factory().for_(Branch::shop, &shop).create().await?;
    let customer = Customer::factory().for_(Customer::shop, &shop).create().await?;
    let order = Order::factory()
        .for_(Order::shop, &shop)
        .for_(Order::branch, &branch)
        .for_(Order::customer, &customer)
        .create()
        .await?;

    let w = wa_owner::notify_owner_warranty_claim(shop.id, order.id, &order.code, &customer.name, "Lem lepas")
        .await?
        .expect("warranty notice queued");
    assert_eq!(w.kind, WaMessageKind::OwnerNotice);
    assert!(w.body.contains("Lem lepas"));

    let p1 = wa_owner::notify_owner_pro_notice(shop.id, OwnerProEvent::Activated, "10 Jan 2027")
        .await?
        .expect("pro activated notice queued");
    assert!(p1.body.contains("sudah aktif sampai 10 Jan 2027"));

    let p7 = wa_owner::notify_owner_pro_notice(shop.id, OwnerProEvent::Expiring7d, "10 Jan 2027")
        .await?
        .expect("7d expiry notice queued");
    assert!(p7.body.contains("7 hari lagi"));

    let p1d = wa_owner::notify_owner_pro_notice(shop.id, OwnerProEvent::Expiring1d, "10 Jan 2027")
        .await?
        .expect("1d expiry notice queued");
    assert!(p1d.body.contains("berakhir besok"));

    Ok(())
}
