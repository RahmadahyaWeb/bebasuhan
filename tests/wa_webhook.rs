use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use app::actions::wa_webhook::{self, WebhookProcessOutcome, WebhookResult};
use app::models::WebhookLog;
use laravel::testing::prelude::*;

fn app_with_secret() -> Application {
    app::testing::configure()
        .with_env("FONNTE_WEBHOOK_SECRET", "top-secret-webhook")
        .create()
}

#[laravel::test(app = app_with_secret)]
async fn webhook_rejects_missing_or_wrong_secret(app: Application) {
    app.post("/api/webhooks/fonnte")
        .json(json!({ "sender": "6281234567890", "message": "cek SKL-123456" }))
        .await
        .assert_unauthorized()
        .assert_json(json!({ "ok": false, "error": "Unauthorized" }));

    app.post("/api/webhooks/fonnte")
        .header("x-fonnte-secret", "wrong-secret")
        .json(json!({ "sender": "6281234567890", "message": "cek SKL-123456" }))
        .await
        .assert_unauthorized();

    app.assert_database_empty("webhook_logs").await;
}

#[laravel::test]
async fn webhook_rejects_all_requests_when_secret_not_configured(app: Application) {
    app.post("/api/webhooks/fonnte")
        .header("x-fonnte-secret", "anything")
        .json(json!({ "sender": "6281234567890", "message": "cek SKL-123456" }))
        .await
        .assert_unauthorized();

    app.assert_database_empty("webhook_logs").await;
}

#[laravel::test(app = app_with_secret)]
async fn webhook_rejects_invalid_or_non_object_json(app: Application) {
    app.post("/api/webhooks/fonnte")
        .header("x-fonnte-secret", "top-secret-webhook")
        .header("content-type", "application/json")
        .body("{not-json")
        .await
        .assert_bad_request();

    app.post("/api/webhooks/fonnte")
        .header("x-fonnte-secret", "top-secret-webhook")
        .header("content-type", "application/json")
        .body("[1, 2, 3]")
        .await
        .assert_bad_request();

    app.assert_database_empty("webhook_logs").await;
}

#[laravel::test(app = app_with_secret)]
async fn webhook_accepts_supported_secret_transports_and_is_idempotent(app: Application) -> laravel::Result<()> {
    app.post("/api/webhooks/fonnte")
        .header("x-fonnte-secret", "top-secret-webhook")
        .json(json!({
            "id": "evt-100",
            "sender": "0812-3456-7890",
            "message": "cek SKL-ABCDEF",
            "device": "6281122334455"
        }))
        .await
        .assert_ok()
        .assert_json(json!({
            "ok": true,
            "duplicate": false,
            "event_id": "fonnte:evt-100",
            "status": "processed"
        }));

    // Duplicate delivery via Authorization Bearer header is ignored idempotently.
    app.post("/api/webhooks/fonnte")
        .token("top-secret-webhook")
        .json(json!({
            "id": "evt-100",
            "sender": "0812-3456-7890",
            "message": "cek SKL-ABCDEF"
        }))
        .await
        .assert_ok()
        .assert_json(json!({
            "ok": true,
            "duplicate": true,
            "event_id": "fonnte:evt-100"
        }));

    app.assert_database_count("webhook_logs", 1).await;
    let stored = WebhookLog::first_where(WebhookLog::event_id.eq("fonnte:evt-100"))
        .await?
        .expect("webhook log must exist");
    assert_eq!(stored.provider, "fonnte");
    assert_eq!(stored.status, "processed");
    assert_eq!(stored.payload["message"], "cek SKL-ABCDEF");
    assert!(stored.processed_at.is_some());

    // Query parameter secret also accepted; missing message/sender stored as ignored.
    app.post("/api/webhooks/fonnte?secret=top-secret-webhook")
        .json(json!({
            "event_id": "status-only-1",
            "state": "delivered"
        }))
        .await
        .assert_ok()
        .assert_json(json!({
            "ok": true,
            "duplicate": false,
            "event_id": "fonnte:status-only-1",
            "status": "ignored"
        }));

    app.assert_database_count("webhook_logs", 2).await;

    Ok(())
}

#[laravel::test]
async fn hash_derived_event_id_deduplicates_duplicate_payloads(_app: Application) -> laravel::Result<()> {
    let calls = Arc::new(AtomicUsize::new(0));
    let payload = json!({
        "sender": "6281234567890",
        "text": "harga",
        "timestamp": "1733300000",
        "device": "6281122334455"
    })
    .as_object()
    .cloned()
    .unwrap();

    let c1 = Arc::clone(&calls);
    let r1 = wa_webhook::handle_fonnte_payload(payload.clone(), move |_msg| async move {
        c1.fetch_add(1, Ordering::SeqCst);
        Ok(WebhookProcessOutcome::default())
    })
    .await?;
    assert!(matches!(r1, WebhookResult::Processed { .. }));

    let c2 = Arc::clone(&calls);
    let r2 = wa_webhook::handle_fonnte_payload(payload, move |_msg| async move {
        c2.fetch_add(1, Ordering::SeqCst);
        Ok(WebhookProcessOutcome::default())
    })
    .await?;
    assert!(matches!(r2, WebhookResult::Duplicate { .. }));
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    Ok(())
}
