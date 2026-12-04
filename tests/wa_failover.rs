use app::actions::{wa_customer, wa_failover};
use app::jobs::{CheckWaDeviceHealthJob, ProcessWaQueueJob};
use app::mail::WaDisconnectAlertMail;
use app::models::{
    Branch, Customer, DeliveryKind, Order, OrderSource, PlatformSetting, Shop, ShopMember, ShopRole, User, WaMessage,
    WaMessageKind, WaMessageStatus, WaOptin, WaOptinStatus, WaSlot,
};
use app::support::order_status::OrderStatus;
use app::support::wa_templates::CustomerNoticeEvent;
use laravel::http::client;
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

fn app_with_failover_env() -> Application {
    app::testing::configure()
        .with_envs([
            ("FONNTE_TOKEN", "primary-token-123"),
            ("FONNTE_TOKEN_BACKUP", "backup-token-456"),
            ("FONNTE_WEBHOOK_SECRET", "failover-hook-secret"),
            ("JANJIYAN_WA_NUMBER", "081122334455"),
            ("JANJIYAN_WA_NUMBER_BACKUP", "089988776655"),
            ("SUPER_ADMIN_EMAIL", "admin@janjiyan.web.id"),
            ("SUPER_ADMIN_WA_PHONE", "081200001111"),
        ])
        .create()
}

#[laravel::test(app = app_with_failover_env)]
async fn simulated_disconnect_triggers_one_shot_email_and_wa_alert_on_state_transition(
    app: Application,
) -> laravel::Result<()> {
    let mail = mail::fake();
    let http = client::fake().with(
        "api.fonnte.com/device",
        client::sequence()
            .push(json!({ "status": true, "device": "6281122334455", "device_status": "connect" }))
            .push(json!({ "status": true, "device": "6281122334455", "device_status": "disconnect" }))
            .push(json!({ "status": true, "device": "6281122334455", "device_status": "disconnect" }))
            .push(json!({ "status": true, "device": "6281122334455", "device_status": "connect" }))
            .push(json!({ "status": true, "device": "6281122334455", "device_status": "disconnect" })),
    );

    // Tick 1: connected -> no alerts.
    app.job(CheckWaDeviceHealthJob).await.assert_succeeded();
    mail.assert_nothing_sent();
    app.assert_database_empty("wa_messages").await;

    // Tick 2: transitions to disconnected -> fires 1 email + 1 WA system_alert.
    app.travel(5.minutes());
    app.job(CheckWaDeviceHealthJob).await.assert_succeeded();
    mail.assert_sent_times::<WaDisconnectAlertMail>(1);
    mail.assert_sent_where::<WaDisconnectAlertMail>(|sent| {
        sent.has_to("admin@janjiyan.web.id") && sent.mailable().slot == "primary" && sent.subject().contains("primary")
    });
    app.assert_database_count("wa_messages", 1).await;
    app.assert_database_has(
        "wa_messages",
        json!({
            "to_phone": "6281200001111",
            "kind": "system_alert",
            "status": "queued"
        }),
    )
    .await;

    // Tick 3: remains disconnected -> one-shot suppresses duplicate alert.
    app.travel(5.minutes());
    app.job(CheckWaDeviceHealthJob).await.assert_succeeded();
    mail.assert_sent_times::<WaDisconnectAlertMail>(1);
    app.assert_database_count("wa_messages", 1).await;

    // Tick 4: reconnects -> no alert.
    app.travel(5.minutes());
    app.job(CheckWaDeviceHealthJob).await.assert_succeeded();

    // Tick 5: disconnects again -> fires 2nd alert.
    app.travel(5.minutes());
    app.job(CheckWaDeviceHealthJob).await.assert_succeeded();
    mail.assert_sent_times::<WaDisconnectAlertMail>(2);
    app.assert_database_count("wa_messages", 2).await;

    http.assert_sent_count(5);
    Ok(())
}

#[laravel::test(app = app_with_failover_env)]
async fn failover_routes_opt_in_links_to_backup_and_blocks_non_reopted_in_notices(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let shop = Shop::factory().pro().create().await?;
    create!(ShopMember {
        shop: &shop,
        user: &user,
        role: ShopRole::Owner,
    })
    .await?;
    let branch = Branch::factory().for_(Branch::shop, &shop).create().await?;
    let customer = create!(Customer {
        shop: &shop,
        name: "Raka Pratama",
        phone: "6281234567444",
    })
    .await?;
    let order = create!(Order {
        shop: &shop,
        branch: &branch,
        customer: &customer,
        code: "SKL-FLV123",
        track_token: "tok_failover_123456789",
        source: OrderSource::Online,
        status: OrderStatus::Diterima,
        delivery: DeliveryKind::AntarSendiri,
        subtotal: 40_000,
        total: 40_000,
    })
    .await?;

    // Customer opted in BEFORE failover on primary number.
    create!(WaOptin {
        shop: &shop,
        phone: &customer.phone,
        status: WaOptinStatus::Aktif,
        source_order_id: Some(order.id),
        updated_at: laravel::now(),
    })
    .await?;

    // Also enqueue an OrderNotice right before failover to verify worker-level R2 defense.
    let pre_failover_msg = wa_customer::enqueue_customer_order_notice(shop.id, order.id, CustomerNoticeEvent::Diterima)
        .await?
        .expect("pre-failover notice queued");

    // Advance 1 minute and switch to backup number.
    app.travel(1.minutes());
    let settings = wa_failover::switch_wa_to_backup(None).await?;
    assert_eq!(settings.active_wa_slot, WaSlot::Backup);
    assert_eq!(settings.backup_wa_number.as_deref(), Some("6289988776655"));
    assert!(settings.wa_failover_at.is_some());

    // Opt-in links on /t/{token}, /t/{token}/nota, and /mulai/wa now point to backup number!
    let shop_host = format!("{}.localhost", shop.slug);
    app.get(format!("/t/{}", order.track_token))
        .header("host", &shop_host)
        .await
        .assert_ok()
        .assert_see("https://wa.me/6289988776655?text=cek%20SKL-FLV123")
        .assert_dont_see("Notif WA aktif");

    app.get(format!("/t/{}/nota", order.track_token))
        .header("host", &shop_host)
        .await
        .assert_ok()
        .assert_see("https://wa.me/6289988776655?text=cek%20SKL-FLV123");

    app.get("/mulai/wa")
        .acting_as(&user)
        .with_session(json!({ "current_shop_id": shop.id }))
        .await
        .assert_ok()
        .assert_see("https://wa.me/6289988776655?text=daftar%20");

    // New status notice is suppressed before re-opt-in.
    assert!(
        wa_customer::enqueue_customer_order_notice(shop.id, order.id, CustomerNoticeEvent::SiapDiambil)
            .await?
            .is_none()
    );

    // Pre-failover queued OrderNotice is blocked by ProcessWaQueueJob under R2 failover rule.
    let http = client::fake().with("api.fonnte.com/send", json!({ "status": true, "id": "backup-msg-1" }));
    app.job(ProcessWaQueueJob {
        max_batch: Some(4),
        skip_sleep: true,
    })
    .await
    .assert_succeeded();

    let blocked = WaMessage::find_or_fail(pre_failover_msg.id).await?;
    assert_eq!(blocked.status, WaMessageStatus::Failed);
    http.assert_nothing_sent();

    // Customer re-opts-in by sending `cek SKL-FLV123` to backup number.
    app.travel(1.minutes());
    app.post("/api/webhooks/fonnte")
        .header("x-fonnte-secret", "failover-hook-secret")
        .json(json!({
            "id": "failover-reoptin-1",
            "sender": &customer.phone,
            "message": "cek SKL-FLV123"
        }))
        .await
        .assert_ok()
        .assert_json(json!({ "action": "cek_pro_optin" }));

    // Re-opted-in customer now receives automated OrderNotice and BotReply via backup token!
    let post_failover_notice =
        wa_customer::enqueue_customer_order_notice(shop.id, order.id, CustomerNoticeEvent::Selesai)
            .await?
            .expect("re-opted-in customer gets notice");
    assert_eq!(post_failover_notice.kind, WaMessageKind::OrderNotice);

    app.job(ProcessWaQueueJob {
        max_batch: Some(4),
        skip_sleep: true,
    })
    .await
    .assert_succeeded();

    http.assert_sent_count(2);
    http.assert_sent(|req| req.has_header("authorization", "backup-token-456"));

    // Switching back to primary clears failover cutoff.
    let restored = wa_failover::switch_wa_to_primary(None).await?;
    assert_eq!(restored.active_wa_slot, WaSlot::Primary);
    assert!(restored.wa_failover_at.is_none());
    assert_eq!(
        PlatformSetting::active_wa_number().await?.as_deref(),
        Some("6281122334455")
    );

    Ok(())
}
