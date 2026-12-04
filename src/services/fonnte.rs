use laravel::http::client;
use laravel::prelude::*;
use serde_json::{Map, Value};

use crate::config::services::FonnteConfig;
use crate::models::WaSlot;

const FONNTE_SEND_URL: &str = "https://api.fonnte.com/send";
const FONNTE_DEVICE_URL: &str = "https://api.fonnte.com/device";

#[derive(Clone, Debug)]
pub struct FonnteSendInput {
    pub target: String,
    pub message: String,
    pub inbox_id: Option<String>,
    pub slot: WaSlot,
    pub token_override: Option<String>,
}

impl FonnteSendInput {
    pub fn new(target: impl Into<String>, message: impl Into<String>, slot: WaSlot) -> Self {
        Self {
            target: target.into(),
            message: message.into(),
            inbox_id: None,
            slot,
            token_override: None,
        }
    }
}

#[derive(Clone, Debug)]
pub enum FonnteSendResult {
    Ok {
        provider_id: Option<String>,
        raw: Value,
    },
    Err {
        error: String,
        retryable: bool,
        raw: Option<Value>,
    },
}

#[derive(Clone, Debug)]
pub enum FonnteDeviceResult {
    Ok {
        connected: bool,
        device: Option<String>,
        device_status: String,
        raw: Value,
    },
    Err {
        error: String,
        raw: Option<Value>,
    },
}

pub fn resolve_fonnte_token(slot: WaSlot, explicit: Option<&str>) -> Option<String> {
    if let Some(raw) = explicit {
        let trimmed = raw.trim();
        return (!trimmed.is_empty()).then(|| trimmed.to_owned());
    }

    let config = laravel::config();
    let fonnte = config.section::<FonnteConfig>();
    let env_val = match slot {
        WaSlot::Primary => fonnte.token.as_deref(),
        WaSlot::Backup => fonnte.backup_token.as_deref(),
    };
    env_val.map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned)
}

pub fn is_connected_status(device_status: &str) -> bool {
    matches!(
        device_status.trim().to_ascii_lowercase().as_str(),
        "connect" | "connected"
    )
}

pub async fn send_message(input: &FonnteSendInput) -> FonnteSendResult {
    let Some(token) = resolve_fonnte_token(input.slot, input.token_override.as_deref()) else {
        let env_name = match input.slot {
            WaSlot::Primary => "FONNTE_TOKEN",
            WaSlot::Backup => "FONNTE_TOKEN_BACKUP",
        };
        return FonnteSendResult::Err {
            error: format!("{env_name} belum diatur"),
            retryable: false,
            raw: None,
        };
    };

    let target = input.target.trim();
    let message = input.message.trim();
    if target.is_empty() || message.is_empty() {
        return FonnteSendResult::Err {
            error: "Target dan isi pesan wajib diisi".to_owned(),
            retryable: false,
            raw: None,
        };
    }

    let mut payload = Map::new();
    payload.insert("target".to_owned(), Value::String(target.to_owned()));
    payload.insert("message".to_owned(), Value::String(message.to_owned()));
    if let Some(inbox_id) = input.inbox_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        payload.insert("inboxid".to_owned(), Value::String(inbox_id.to_owned()));
    }

    // Fonnte expects the raw device token in Authorization without a Bearer prefix.
    let response = match client::post(FONNTE_SEND_URL)
        .header("Authorization", &token)
        .timeout(15.seconds())
        .json(Value::Object(payload))
        .await
    {
        Ok(res) => res,
        Err(err) => {
            return FonnteSendResult::Err {
                error: format!("Fonnte network error: {err}"),
                retryable: true,
                raw: None,
            };
        }
    };

    let status_code = response.status();
    let raw = parse_body_as_object(&response.text());

    if !response.successful() {
        let reason = raw
            .get("reason")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| format!("HTTP {}", status_code.as_u16()));
        return FonnteSendResult::Err {
            error: format!("Fonnte send failed: {reason}"),
            retryable: status_code.is_server_error() || status_code == 429,
            raw: Some(raw),
        };
    }

    if raw.get("status").and_then(Value::as_bool) != Some(true) {
        let reason = raw
            .get("reason")
            .and_then(Value::as_str)
            .or_else(|| raw.get("detail").and_then(Value::as_str))
            .unwrap_or("Fonnte menolak pengiriman pesan")
            .to_owned();
        let retryable = !reason.to_ascii_lowercase().contains("token invalid");
        return FonnteSendResult::Err {
            error: reason,
            retryable,
            raw: Some(raw),
        };
    }

    let provider_id = extract_provider_id(&raw);
    FonnteSendResult::Ok { provider_id, raw }
}

pub async fn check_device(slot: WaSlot, explicit_token: Option<&str>) -> FonnteDeviceResult {
    let Some(token) = resolve_fonnte_token(slot, explicit_token) else {
        let env_name = match slot {
            WaSlot::Primary => "FONNTE_TOKEN",
            WaSlot::Backup => "FONNTE_TOKEN_BACKUP",
        };
        return FonnteDeviceResult::Err {
            error: format!("{env_name} belum diatur"),
            raw: None,
        };
    };

    let response = match client::post(FONNTE_DEVICE_URL)
        .header("Authorization", &token)
        .timeout(15.seconds())
        .await
    {
        Ok(res) => res,
        Err(err) => {
            return FonnteDeviceResult::Err {
                error: format!("Fonnte network error: {err}"),
                raw: None,
            };
        }
    };

    let status_code = response.status();
    let raw = parse_body_as_object(&response.text());

    if !response.successful() {
        let reason = raw
            .get("reason")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| format!("HTTP {}", status_code.as_u16()));
        return FonnteDeviceResult::Err {
            error: format!("Fonnte device check failed: {reason}"),
            raw: Some(raw),
        };
    }

    if raw.get("status").and_then(Value::as_bool) != Some(true) {
        let reason = raw
            .get("reason")
            .and_then(Value::as_str)
            .unwrap_or("Token atau perangkat tidak valid")
            .to_owned();
        return FonnteDeviceResult::Err {
            error: reason,
            raw: Some(raw),
        };
    }

    let device_status = raw
        .get("device_status")
        .and_then(Value::as_str)
        .unwrap_or("unknown")
        .to_ascii_lowercase();
    let connected = is_connected_status(&device_status);
    let device = raw.get("device").and_then(Value::as_str).map(str::to_owned);

    FonnteDeviceResult::Ok {
        connected,
        device,
        device_status,
        raw,
    }
}

fn parse_body_as_object(text: &str) -> Value {
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(map)) => Value::Object(map),
        _ => serde_json::json!({ "body": text }),
    }
}

fn extract_provider_id(raw: &Value) -> Option<String> {
    match raw.get("id")? {
        Value::String(s) => {
            let trimmed = s.trim();
            (!trimmed.is_empty()).then(|| trimmed.to_owned())
        }
        Value::Number(n) => Some(n.to_string()),
        Value::Array(arr) => match arr.first()? {
            Value::String(s) => {
                let trimmed = s.trim();
                (!trimmed.is_empty()).then(|| trimmed.to_owned())
            }
            Value::Number(n) => Some(n.to_string()),
            _ => None,
        },
        _ => None,
    }
}
