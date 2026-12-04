use laravel::db;
use laravel::http::Request;
use laravel::model::{create, update};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

use crate::config::services::FonnteConfig;
use crate::models::WebhookLog;
use crate::support::shop_rules::normalize_whatsapp;

#[derive(Clone, Debug)]
pub struct IncomingFonnteMessage {
    pub event_id: String,
    pub sender: String,
    pub raw_sender: String,
    pub message: String,
    pub device: Option<String>,
    pub sender_name: Option<String>,
    pub inbox_id: Option<String>,
    pub timestamp: Option<String>,
    pub raw: Map<String, Value>,
}

#[derive(Clone, Debug)]
pub struct WebhookProcessOutcome {
    pub status: &'static str,
    pub action: Option<String>,
}

impl Default for WebhookProcessOutcome {
    fn default() -> Self {
        Self {
            status: "processed",
            action: None,
        }
    }
}

#[derive(Clone, Debug)]
pub enum WebhookResult {
    Duplicate {
        event_id: String,
    },
    Processed {
        event_id: String,
        status: &'static str,
        action: Option<String>,
    },
    Error {
        event_id: String,
        error: String,
    },
}

pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    let max_len = a.len().max(b.len());
    let mut diff = a.len() ^ b.len();
    for i in 0..max_len {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        diff |= usize::from(x ^ y);
    }
    diff == 0
}

pub fn extract_webhook_secret(request: &Request, query_secret: Option<&str>) -> Option<String> {
    if let Some(val) = request
        .header("x-fonnte-secret")
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Some(val.to_owned());
    }
    if let Some(val) = request
        .header("x-webhook-secret")
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Some(val.to_owned());
    }
    if let Some(auth) = request.header("authorization").map(str::trim).filter(|s| !s.is_empty()) {
        let token = if auth.len() >= 7 && auth[..7].eq_ignore_ascii_case("bearer ") {
            auth[7..].trim()
        } else {
            auth
        };
        if !token.is_empty() {
            return Some(token.to_owned());
        }
    }
    query_secret.map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned)
}

pub fn verify_webhook_secret(request: &Request, query_secret: Option<&str>) -> bool {
    let config = laravel::config();
    let expected = config
        .section::<FonnteConfig>()
        .webhook_secret
        .as_deref()
        .map(str::trim)
        .unwrap_or("");
    if expected.is_empty() {
        return false;
    }
    let Some(provided) = extract_webhook_secret(request, query_secret) else {
        return false;
    };
    constant_time_eq(provided.as_bytes(), expected.as_bytes())
}

fn as_trimmed_string(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(s)) => s.trim().to_owned(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

pub fn derive_event_id(payload: &Map<String, Value>) -> String {
    let explicit = [payload.get("event_id"), payload.get("inboxid"), payload.get("id")]
        .into_iter()
        .map(as_trimmed_string)
        .find(|s| !s.is_empty());

    if let Some(id) = explicit {
        return format!("fonnte:{id}").chars().take(128).collect();
    }

    let sender = as_trimmed_string(payload.get("sender"));
    let message = as_trimmed_string(payload.get("message").or_else(|| payload.get("text")));
    let timestamp = as_trimmed_string(payload.get("timestamp"));
    let device = as_trimmed_string(payload.get("device"));

    let mut hasher = Sha256::new();
    hasher.update(format!("{device}|{sender}|{timestamp}|{message}").as_bytes());
    let digest = hasher.finalize();
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    format!("fonnte:hash:{hex}")
}

pub fn parse_incoming_message(event_id: &str, payload: &Map<String, Value>) -> Option<IncomingFonnteMessage> {
    let raw_sender = as_trimmed_string(payload.get("sender"));
    let sender = normalize_whatsapp(&raw_sender)?;
    let message = as_trimmed_string(payload.get("message").or_else(|| payload.get("text")));
    if message.is_empty() {
        return None;
    }

    let opt_str = |key: &str| {
        let s = as_trimmed_string(payload.get(key));
        (!s.is_empty()).then_some(s)
    };

    Some(IncomingFonnteMessage {
        event_id: event_id.to_owned(),
        sender,
        raw_sender,
        message,
        device: opt_str("device"),
        sender_name: opt_str("name"),
        inbox_id: opt_str("inboxid"),
        timestamp: opt_str("timestamp"),
        raw: payload.clone(),
    })
}

pub async fn handle_fonnte_payload<F, Fut>(payload: Map<String, Value>, on_message: F) -> laravel::Result<WebhookResult>
where
    F: FnOnce(IncomingFonnteMessage) -> Fut,
    Fut: std::future::Future<Output = laravel::Result<WebhookProcessOutcome>>,
{
    let event_id = derive_event_id(&payload);
    let raw_json = Value::Object(payload.clone());

    let inserted = create!(WebhookLog {
        provider: "fonnte",
        event_id: &event_id,
        payload: raw_json,
        status: "received",
        created_at: laravel::now(),
    })
    .await;

    let mut log = match inserted {
        Ok(row) => row,
        Err(err) if db::is_unique_violation(&err) => {
            return Ok(WebhookResult::Duplicate { event_id });
        }
        Err(err) => return Err(err),
    };

    let Some(incoming) = parse_incoming_message(&event_id, &payload) else {
        update!(log {
            status: "ignored",
            processed_at: laravel::now(),
        })
        .await?;
        return Ok(WebhookResult::Processed {
            event_id,
            status: "ignored",
            action: None,
        });
    };

    match on_message(incoming).await {
        Ok(outcome) => {
            update!(log {
                status: outcome.status,
                processed_at: laravel::now(),
                error: None::<String>,
            })
            .await?;
            Ok(WebhookResult::Processed {
                event_id,
                status: outcome.status,
                action: outcome.action,
            })
        }
        Err(err) => {
            let msg: String = err.to_string().chars().take(1000).collect();
            update!(log {
                status: "error",
                processed_at: laravel::now(),
                error: Some(msg.clone()),
            })
            .await?;
            Ok(WebhookResult::Error { event_id, error: msg })
        }
    }
}
