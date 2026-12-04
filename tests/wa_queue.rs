use app::actions::wa::{
    self, DisallowedWaKindError, EnqueueWaInput, MAX_DELAY_MS, MAX_WA_ATTEMPTS, MIN_DELAY_MS, WaQueueOptions,
    pick_random_delay_ms, process_wa_queue,
};
use app::jobs::{EnqueueWaMessageJob, ProcessWaQueueJob};
use app::models::{PlatformSetting, Shop, WaMessage, WaMessageKind, WaMessageStatus};
use laravel::http::client;
use laravel::model::update;
use laravel::testing::prelude::*;

fn app_with_fonnte() -> Application {
    app::testing::configure()
        .with_envs([
            ("FONNTE_TOKEN", "primary-token-123"),
            ("JANJIYAN_WA_NUMBER", "081122334455"),
        ])
        .create()
}

#[laravel::test(app = app_with_fonnte)]
async fn promo_message_kind_is_hard_rejected_at_code_level(app: Application) -> laravel::Result<()> {
    let shop = Shop::factory().pro().create().await?;
    let http = client::fake();

    let err = wa::enqueue_raw_kind("promo", Some(shop.id), None, "081234567890", "Diskon 50%!")
        .await
        .expect_err("promo kind must be rejected");
    assert!(err.downcast_ref::<DisallowedWaKindError>().is_some());

    let broadcast_err = wa::enqueue_raw_kind("broadcast", Some(shop.id), None, "081234567890", "Broadcast!")
        .await
        .expect_err("broadcast kind must be rejected");
    assert!(broadcast_err.downcast_ref::<DisallowedWaKindError>().is_some());

    // Direct job test verifying EnqueueWaMessageJob fails when given "promo".
    app.job(EnqueueWaMessageJob {
        kind: "promo".to_owned(),
        shop_id: Some(shop.id),
        order_id: None,
        to_phone: "081234567890".to_owned(),
        body: "Promo spesial".to_owned(),
    })
    .await
    .assert_failed_with::<DisallowedWaKindError>();

    app.assert_database_count("wa_messages", 0).await;
    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn random_pacing_delay_stays_between_5_and_15_seconds(_app: Application) {
    for _ in 0..50 {
        let delay = pick_random_delay_ms();
        assert!(
            (MIN_DELAY_MS..=MAX_DELAY_MS).contains(&delay),
            "delay {delay} ms out of 5000..=15000 range"
        );
    }
}

#[laravel::test(app = app_with_fonnte)]
async fn direct_queue_job_sends_queued_messages_with_pacing(app: Application) -> laravel::Result<()> {
    let shop = Shop::factory().pro().create().await?;
    let http = client::fake().with(
        "api.fonnte.com/send",
        client::sequence()
            .push(json!({ "status": true, "id": "p-1" }))
            .push(json!({ "status": true, "id": "p-2" })),
    );

    let m1 = wa::enqueue(EnqueueWaInput {
        shop_id: Some(shop.id),
        order_id: None,
        to_phone: "081234567890".to_owned(),
        body: "Pesan pertama".to_owned(),
        kind: WaMessageKind::OrderNotice,
    })
    .await?;
    let m2 = wa::enqueue(EnqueueWaInput {
        shop_id: Some(shop.id),
        order_id: None,
        to_phone: "081234567891".to_owned(),
        body: "Pesan kedua".to_owned(),
        kind: WaMessageKind::OwnerNotice,
    })
    .await?;

    app.job(ProcessWaQueueJob {
        max_batch: Some(4),
        skip_sleep: true,
    })
    .await
    .assert_succeeded();

    http.assert_sent_count(2);

    let m1 = WaMessage::find_or_fail(m1.id).await?;
    let m2 = WaMessage::find_or_fail(m2.id).await?;
    assert_eq!(m1.status, WaMessageStatus::Sent);
    assert_eq!(m1.provider_id.as_deref(), Some("p-1"));
    assert_eq!(m1.attempts, 1);
    assert!(m1.sent_at.is_some());
    assert_eq!(m2.status, WaMessageStatus::Sent);
    assert_eq!(m2.provider_id.as_deref(), Some("p-2"));

    Ok(())
}

#[laravel::test(app = app_with_fonnte)]
async fn queue_worker_enforces_configurable_hourly_and_daily_caps(app: Application) -> laravel::Result<()> {
    let shop = Shop::factory().pro().create().await?;
    let mut settings = PlatformSetting::singleton().await?;
    update!(settings {
        hourly_limit: 1,
        daily_limit: 2,
    })
    .await?;

    let http = client::fake().with("api.fonnte.com/send", json!({ "status": true, "id": "ok-cap" }));

    for idx in 1..=3 {
        wa::enqueue(EnqueueWaInput {
            shop_id: Some(shop.id),
            order_id: None,
            to_phone: format!("08123456789{idx}"),
            body: format!("Pesan {idx}"),
            kind: WaMessageKind::OrderNotice,
        })
        .await?;
    }

    // First run sends 1 message and stops on hourly cap (1/hour).
    let r1 = process_wa_queue(WaQueueOptions {
        max_batch: 4,
        skip_sleep: true,
        ..Default::default()
    })
    .await?;
    assert_eq!(r1.sent, 1);
    assert!(r1.skipped_limit);
    assert!(r1.delays_ms.is_empty());

    // Travel 61 minutes: hourly window clears, 2nd message sends, then daily cap (2/day) blocks the 3rd.
    app.travel(61.minutes());
    let r2 = process_wa_queue(WaQueueOptions {
        max_batch: 4,
        skip_sleep: true,
        ..Default::default()
    })
    .await?;
    assert_eq!(r2.sent, 1);
    assert!(r2.skipped_limit);

    // Another 61 minutes later in the same day: still blocked by daily cap (2/day).
    app.travel(61.minutes());
    let r3 = process_wa_queue(WaQueueOptions {
        max_batch: 4,
        skip_sleep: true,
        ..Default::default()
    })
    .await?;
    assert_eq!(r3.sent, 0);
    assert!(r3.skipped_limit);

    // Travel past 24 hours: 3rd message now sends cleanly.
    app.travel(24.hours());
    let r4 = process_wa_queue(WaQueueOptions {
        max_batch: 4,
        skip_sleep: true,
        ..Default::default()
    })
    .await?;
    assert_eq!(r4.sent, 1);
    assert!(!r4.skipped_limit);

    http.assert_sent_count(3);

    Ok(())
}

#[laravel::test(app = app_with_fonnte)]
async fn queue_job_retries_up_to_three_attempts_with_backoff_then_fails(app: Application) -> laravel::Result<()> {
    let shop = Shop::factory().pro().create().await?;
    let http = client::fake().with(
        "api.fonnte.com/send",
        client::sequence()
            .push(client::response().status(503).json(json!({ "reason": "temp 1" })))
            .push(client::response().status(503).json(json!({ "reason": "temp 2" })))
            .push(client::response().status(503).json(json!({ "reason": "temp 3" }))),
    );

    let msg = wa::enqueue(EnqueueWaInput {
        shop_id: Some(shop.id),
        order_id: None,
        to_phone: "081234567890".to_owned(),
        body: "Coba retry".to_owned(),
        kind: WaMessageKind::OrderNotice,
    })
    .await?;

    // Attempt 1 fails -> queued with 2m backoff.
    app.job(ProcessWaQueueJob {
        max_batch: Some(4),
        skip_sleep: true,
    })
    .await
    .assert_succeeded();

    let after_1 = WaMessage::find_or_fail(msg.id).await?;
    assert_eq!(after_1.status, WaMessageStatus::Queued);
    assert_eq!(after_1.attempts, 1);
    assert!(after_1.next_retry_at.is_some());

    // Running immediately before backoff elapses must not claim the message again.
    app.job(ProcessWaQueueJob {
        max_batch: Some(4),
        skip_sleep: true,
    })
    .await
    .assert_succeeded();
    http.assert_sent_count(1);

    // Travel 2m1s -> attempt 2 fails -> queued with 5m backoff.
    app.travel(121.seconds());
    app.job(ProcessWaQueueJob {
        max_batch: Some(4),
        skip_sleep: true,
    })
    .await
    .assert_succeeded();

    let after_2 = WaMessage::find_or_fail(msg.id).await?;
    assert_eq!(after_2.status, WaMessageStatus::Queued);
    assert_eq!(after_2.attempts, 2);

    // Travel 5m1s -> attempt 3 fails -> permanently failed.
    app.travel(301.seconds());
    app.job(ProcessWaQueueJob {
        max_batch: Some(4),
        skip_sleep: true,
    })
    .await
    .assert_succeeded();

    let after_3 = WaMessage::find_or_fail(msg.id).await?;
    assert_eq!(after_3.status, WaMessageStatus::Failed);
    assert_eq!(after_3.attempts, MAX_WA_ATTEMPTS);
    assert!(after_3.next_retry_at.is_none());
    assert!(after_3.last_error.as_deref().is_some_and(|e| e.contains("temp 3")));
    http.assert_sent_count(3);

    Ok(())
}

#[laravel::test(app = app_with_fonnte)]
async fn non_retryable_fonnte_error_fails_on_first_attempt(app: Application) -> laravel::Result<()> {
    let shop = Shop::factory().pro().create().await?;
    let http = client::fake().with(
        "api.fonnte.com/send",
        json!({ "status": false, "reason": "token invalid" }),
    );

    let msg = wa::enqueue(EnqueueWaInput {
        shop_id: Some(shop.id),
        order_id: None,
        to_phone: "081234567890".to_owned(),
        body: "Test non retryable".to_owned(),
        kind: WaMessageKind::OrderNotice,
    })
    .await?;

    app.job(ProcessWaQueueJob {
        max_batch: Some(4),
        skip_sleep: true,
    })
    .await
    .assert_succeeded();

    let updated = WaMessage::find_or_fail(msg.id).await?;
    assert_eq!(updated.status, WaMessageStatus::Failed);
    assert_eq!(updated.attempts, 1);
    http.assert_sent_count(1);

    Ok(())
}
