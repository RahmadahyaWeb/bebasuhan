use laravel::head::{self, Head, Robots};
use laravel::prelude::*;
use laravel::view::View;
use serde::Serialize;

use crate::actions::admin::{self, ADMIN_TZ};
use crate::models::{PlatformWaTemplate, WaSlot};
use crate::support::format::{format_datetime_tz, phone_display, rupiah};
use crate::support::wa_templates::{
    OFFICIAL_WA_EVENTS, OfficialWaEvent, STOP_FOOTER, WA_TEMPLATE_MAX_LEN, shop_track_url, time_greeting_period,
};

const SAMPLE_TZ: &str = "Asia/Makassar";

#[derive(Serialize)]
struct TemplateView {
    key: &'static str,
    label: &'static str,
    description: &'static str,
    draft: String,
    default_text: &'static str,
    is_custom: bool,
    variables: &'static [(&'static str, &'static str)],
}

const ORDER_VARIABLES: &[(&str, &str)] = &[
    ("{nama}", "Nama depan"),
    ("{nama_lengkap}", "Nama lengkap"),
    ("{salam_waktu}", "Pagi / siang / sore / malam"),
    ("{toko}", "Nama toko"),
    ("{kode}", "Kode order"),
    ("{layanan}", "Ringkasan layanan"),
    ("{total}", "Total nominal"),
    ("{status_bayar}", "Status bayar"),
    ("{estimasi}", "Estimasi selesai"),
    ("{link_lacak}", "Link lacak & nota"),
];

const PICKUP_REMINDER_VARIABLES: &[(&str, &str)] = &[
    ("{nama}", "Nama depan"),
    ("{nama_lengkap}", "Nama lengkap"),
    ("{salam_waktu}", "Pagi / siang / sore / malam"),
    ("{toko}", "Nama toko"),
    ("{kode}", "Kode order"),
    ("{hari_siap}", "Lama hari siap"),
    ("{pengingat_ke}", "Pengingat ke-"),
    ("{biaya_simpan}", "Biaya simpan"),
    ("{total}", "Total tagihan"),
    ("{status_bayar}", "Status bayar"),
    ("{link_lacak}", "Link lacak & nota"),
];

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
    let saved = PlatformWaTemplate::query().get().await?;
    let templates: Vec<TemplateView> = OFFICIAL_WA_EVENTS
        .iter()
        .map(|&event| {
            let custom = saved
                .iter()
                .find(|row| row.event == event.key())
                .and_then(|row| row.template.clone())
                .filter(|t| !t.trim().is_empty());
            TemplateView {
                key: event.key(),
                label: event.label(),
                description: event.description(),
                is_custom: custom.is_some(),
                draft: custom.unwrap_or_else(|| event.default_template().to_owned()),
                default_text: event.default_template(),
                variables: match event {
                    OfficialWaEvent::Notice(_) => ORDER_VARIABLES,
                    OfficialWaEvent::PickupReminder => PICKUP_REMINDER_VARIABLES,
                },
            }
        })
        .collect();
    let sample = serde_json::json!({
        "{nama}": "Dina",
        "{nama_lengkap}": "Dina Kartika",
        "{salam_waktu}": time_greeting_period(SAMPLE_TZ),
        "{toko}": "Soklenn",
        "{kode}": "SKL-7Q4M2X",
        "{layanan}": "2 pasang (Deep Clean, Regular Clean)",
        "{total}": rupiah(70_000),
        "{status_bayar}": "Belum bayar",
        "{status_bayar_lunas}": "Lunas",
        "{estimasi}": "5 Des 2026",
        "{hari_siap}": "5",
        "{pengingat_ke}": "1",
        "{biaya_simpan}": rupiah(5_000),
        "{link_lacak}": shop_track_url("soklenn", "CONTOH-TOKEN-LACAK"),
    });

    Ok(view(
        "admin.wa",
        data! {
            device,
            queue,
            logs,
            templates,
            sample => sample.to_string(),
            max_len => WA_TEMPLATE_MAX_LEN,
            stop_footer => STOP_FOOTER,
            admin_nav => "wa",
        },
    ))
}
