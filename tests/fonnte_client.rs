use app::models::{
    PlatformSetting, Shop, WaMessage, WaMessageKind, WaMessageStatus, WaOptin, WaOptinStatus, WaSlot, WebhookLog,
};
use app::services::fonnte::{FonnteDeviceResult, FonnteSendInput, FonnteSendResult, check_device, send_message};
use laravel::http::{Method, client};
use laravel::model::create;
use laravel::testing::prelude::*;

fn app_with_fonnte() -> Application {
    app::testing::configure()
        .with_envs([
            ("FONNTE_TOKEN", "primary-token-123"),
            ("FONNTE_TOKEN_BACKUP", "backup-token-456"),
            ("JANJIYAN_WA_NUMBER", "081122334455"),
            ("JANJIYAN_WA_NUMBER_BACKUP", "089988776655"),
        ])
        .create()
}

#[laravel::test(app = app_with_fonnte)]
async fn fonnte_send_message_sends_raw_token_and_extracts_provider_id(_app: Application) {
    let http = client::fake().with(
        "api.fonnte.com/send",
        json!({
            "status": true,
            "id": ["msg-abc-123"]
        }),
    );

    let mut input = FonnteSendInput::new("6281234567890", "Halo dari Bebasuhan", WaSlot::Primary);
    input.inbox_id = Some("inb-9".to_owned());

    let res = send_message(&input).await;
    match res {
        FonnteSendResult::Ok { provider_id, .. } => {
            assert_eq!(provider_id.as_deref(), Some("msg-abc-123"));
        }
        FonnteSendResult::Err { error, .. } => panic!("expected Ok, got Err: {error}"),
    }

    http.assert_sent(|req| {
        req.method() == Method::POST
            && req.url() == "https://api.fonnte.com/send"
            && req.has_header("authorization", "primary-token-123")
            && req.data()["target"] == "6281234567890"
            && req.data()["message"] == "Halo dari Bebasuhan"
            && req.data()["inboxid"] == "inb-9"
    });
}

#[laravel::test(app = app_with_fonnte)]
async fn fonnte_send_message_uses_backup_token_for_backup_slot(_app: Application) {
    let http = client::fake().with(
        "api.fonnte.com/send",
        json!({
            "status": true,
            "id": 998877
        }),
    );

    let input = FonnteSendInput::new("6281234567890", "Balasan cadangan", WaSlot::Backup);
    let res = send_message(&input).await;
    match res {
        FonnteSendResult::Ok { provider_id, .. } => {
            assert_eq!(provider_id.as_deref(), Some("998877"));
        }
        FonnteSendResult::Err { error, .. } => panic!("expected Ok, got Err: {error}"),
    }

    http.assert_sent(|req| req.has_header("authorization", "backup-token-456"));
}

#[laravel::test(app = app_with_fonnte)]
async fn fonnte_send_message_handles_errors_and_retryability(_app: Application) {
    let http = client::fake().with(
        "api.fonnte.com/send",
        client::sequence()
            .push(
                client::response()
                    .status(503)
                    .json(json!({ "reason": "upstream down" })),
            )
            .push(client::response().status(429).json(json!({ "reason": "rate limit" })))
            .push(client::response().status(400).json(json!({ "reason": "bad target" })))
            .push(json!({ "status": false, "reason": "token invalid" }))
            .push(client::failed_connection()),
    );

    let input = FonnteSendInput::new("6281234567890", "Test", WaSlot::Primary);

    assert!(matches!(
        send_message(&input).await,
        FonnteSendResult::Err { retryable: true, .. }
    ));
    assert!(matches!(
        send_message(&input).await,
        FonnteSendResult::Err { retryable: true, .. }
    ));
    assert!(matches!(
        send_message(&input).await,
        FonnteSendResult::Err { retryable: false, .. }
    ));
    assert!(matches!(
        send_message(&input).await,
        FonnteSendResult::Err { retryable: false, .. }
    ));
    assert!(matches!(
        send_message(&input).await,
        FonnteSendResult::Err { retryable: true, .. }
    ));

    http.assert_sent_count(5);
}

#[laravel::test]
async fn fonnte_send_rejects_missing_token_or_blank_fields(_app: Application) {
    let http = client::fake();

    let empty_target = FonnteSendInput {
        target: "   ".to_owned(),
        message: "Halo".to_owned(),
        inbox_id: None,
        slot: WaSlot::Primary,
        token_override: Some("tok".to_owned()),
    };
    assert!(matches!(
        send_message(&empty_target).await,
        FonnteSendResult::Err { retryable: false, .. }
    ));

    let missing_token = FonnteSendInput {
        target: "6281234567890".to_owned(),
        message: "Halo".to_owned(),
        inbox_id: None,
        slot: WaSlot::Primary,
        token_override: Some("   ".to_owned()),
    };
    assert!(matches!(
        send_message(&missing_token).await,
        FonnteSendResult::Err { retryable: false, .. }
    ));

    http.assert_nothing_sent();
}

#[laravel::test(app = app_with_fonnte)]
async fn fonnte_check_device_reports_connected_and_disconnected_states(_app: Application) {
    let http = client::fake().with(
        "api.fonnte.com/device",
        client::sequence()
            .push(json!({ "status": true, "device": "6281122334455", "device_status": "connect" }))
            .push(json!({ "status": true, "device": "6281122334455", "device_status": "disconnect" }))
            .push(client::failed_connection()),
    );

    match check_device(WaSlot::Primary, None).await {
        FonnteDeviceResult::Ok {
            connected,
            device,
            device_status,
            ..
        } => {
            assert!(connected);
            assert_eq!(device.as_deref(), Some("6281122334455"));
            assert_eq!(device_status, "connect");
        }
        FonnteDeviceResult::Err { error, .. } => panic!("expected Ok, got Err: {error}"),
    }

    match check_device(WaSlot::Primary, None).await {
        FonnteDeviceResult::Ok {
            connected,
            device_status,
            ..
        } => {
            assert!(!connected);
            assert_eq!(device_status, "disconnect");
        }
        FonnteDeviceResult::Err { error, .. } => panic!("expected Ok, got Err: {error}"),
    }

    assert!(matches!(
        check_device(WaSlot::Primary, None).await,
        FonnteDeviceResult::Err { .. }
    ));

    http.assert_sent_count(3);
}

#[laravel::test(app = app_with_fonnte)]
async fn wa_tables_and_models_persist_and_enforce_uniqueness(app: Application) -> laravel::Result<()> {
    let settings = PlatformSetting::singleton().await?;
    assert_eq!(settings.id, 1);
    assert_eq!(settings.active_wa_slot, WaSlot::Primary);
    assert_eq!(settings.primary_wa_number.as_deref(), Some("6281122334455"));
    assert_eq!(settings.backup_wa_number.as_deref(), Some("6289988776655"));
    assert_eq!(settings.hourly_limit, 30);
    assert_eq!(settings.daily_limit, 200);

    let shop = Shop::factory().pro().create().await?;
    let shop_id = shop.id;
    let msg = WaMessage::factory()
        .state(move |m, _| m.shop_id(Some(shop_id)).kind(WaMessageKind::OrderNotice))
        .create()
        .await?;
    assert_eq!(msg.status, WaMessageStatus::Queued);
    assert_eq!(msg.attempts, 0);

    let optin = WaOptin::factory()
        .state(move |o, _| o.shop_id(shop_id).phone("6281234567890"))
        .create()
        .await?;
    assert_eq!(optin.status, WaOptinStatus::Aktif);

    let dup_optin = create!(WaOptin {
        shop_id: shop.id,
        phone: "6281234567890",
        status: WaOptinStatus::Berhenti,
        updated_at: laravel::now(),
    })
    .await;
    assert!(dup_optin.is_err());

    let log = WebhookLog::factory().create().await?;
    app.assert_model_exists(&log).await;

    let dup_log = create!(WebhookLog {
        provider: "fonnte",
        event_id: &log.event_id,
        payload: json!({ "dup": true }),
        created_at: laravel::now(),
    })
    .await;
    assert!(dup_log.is_err());

    Ok(())
}
