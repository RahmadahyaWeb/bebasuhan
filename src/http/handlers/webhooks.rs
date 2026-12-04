use laravel::http::{Json, StatusCode};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::wa_bot;
use crate::actions::wa_webhook::{self, WebhookResult};

#[laravel::query]
pub struct WebhookSecretQuery {
    pub secret: Option<String>,
}

pub async fn fonnte(Query(query): Query<WebhookSecretQuery>, request: Request) -> laravel::Result<Response> {
    if !wa_webhook::verify_webhook_secret(&request, query.secret.as_deref()) {
        return Ok((
            StatusCode::UNAUTHORIZED,
            Json(json!({ "ok": false, "error": "Unauthorized" })),
        )
            .into_response());
    }

    let Some(raw_bytes) = request.content() else {
        return Ok((
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": "Invalid JSON payload" })),
        )
            .into_response());
    };

    let parsed = match serde_json::from_slice::<Value>(raw_bytes) {
        Ok(Value::Object(map)) => map,
        Ok(_) => {
            return Ok((
                StatusCode::BAD_REQUEST,
                Json(json!({ "ok": false, "error": "Payload must be a JSON object" })),
            )
                .into_response());
        }
        Err(_) => {
            return Ok((
                StatusCode::BAD_REQUEST,
                Json(json!({ "ok": false, "error": "Invalid JSON payload" })),
            )
                .into_response());
        }
    };

    let result = wa_webhook::handle_fonnte_payload(parsed, wa_bot::route_incoming_message).await?;

    match result {
        WebhookResult::Duplicate { event_id } => Ok(Json(json!({
            "ok": true,
            "duplicate": true,
            "event_id": event_id,
        }))
        .into_response()),
        WebhookResult::Processed {
            event_id,
            status,
            action,
        } => Ok(Json(json!({
            "ok": true,
            "duplicate": false,
            "event_id": event_id,
            "status": status,
            "action": action,
        }))
        .into_response()),
        WebhookResult::Error { event_id, error } => Ok((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({
                "ok": false,
                "event_id": event_id,
                "error": error,
            })),
        )
            .into_response()),
    }
}
