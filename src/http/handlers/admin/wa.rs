use laravel::head::{self, Head, Robots};
use laravel::prelude::*;
use laravel::view::View;
use serde::Serialize;

use crate::actions::admin::{self, ADMIN_TZ};
use crate::models::WaSlot;
use crate::support::format::{format_datetime_tz, phone_display};

#[derive(Serialize)]
struct WebhookRowView {
    id: u64,
    created_label: String,
    sender: String,
    message: String,
    status: String,
    error: Option<String>,
}

/// Fonnte device health, send queue, limits and the latest incoming webhooks.
pub async fn index() -> laravel::Result<View> {
    head::merge(Head::new().title("WhatsApp · Super-admin").robots(Robots::None));
    let panel = admin::wa_panel().await?;
    let s = &panel.settings;
    let raw = s.wa_device_status.to_lowercase();
    let connected = raw == "connect" || raw == "connected";
    let down = !connected && s.wa_device_status != "unknown";
    let on_backup = s.active_wa_slot == WaSlot::Backup;
    let active_number = if on_backup {
        &s.backup_wa_number
    } else {
        &s.primary_wa_number
    };
    let device = serde_json::json!({
        "connected": connected,
        "down": down,
        "state_label": if connected { "Terhubung" } else if down { "Putus" } else { "Belum dicek" },
        "raw_status": s.wa_device_status.clone(),
        "checked_label": s.wa_last_checked_at.map(|t| format_datetime_tz(t, ADMIN_TZ)),
        "on_backup": on_backup,
        "active_number": active_number.as_deref().map(phone_display),
        "failover_label": s.wa_failover_at.map(|t| format_datetime_tz(t, ADMIN_TZ)),
        "hourly_limit": s.hourly_limit,
        "daily_limit": s.daily_limit,
    });
    let queue = serde_json::json!({
        "queued": panel.queue.queued,
        "sent_24h": panel.queue.sent_24h,
        "failed_24h": panel.queue.failed_24h,
        "failed": panel.queue.failed,
    });
    let logs: Vec<WebhookRowView> = panel
        .logs
        .into_iter()
        .map(|row| WebhookRowView {
            id: row.log.id,
            created_label: format_datetime_tz(row.log.created_at, ADMIN_TZ),
            sender: row.sender,
            message: row.message,
            status: row.log.status.clone(),
            error: row.log.error.clone(),
        })
        .collect();
    Ok(view("admin.wa", data! { device, queue, logs, admin_nav => "wa" }))
}
