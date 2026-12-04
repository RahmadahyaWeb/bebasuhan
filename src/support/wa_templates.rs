use std::collections::BTreeSet;

use laravel::time::civil::Date;

use crate::config::janjiyan::JanjiyanConfig;
use crate::models::{OrderItem, PayStatus};
use crate::support::format::{format_date_id, rupiah};
use crate::support::order_status::OrderStatus;
use crate::support::privacy::first_name;

pub const STOP_FOOTER: &str = "Balas STOP untuk berhenti.";
const DEFAULT_ROOT_DOMAIN: &str = "janjiyan.web.id";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CustomerNoticeEvent {
    Diterima,
    Lunas,
    SiapDiambil,
    Diantar,
    Selesai,
}

impl CustomerNoticeEvent {
    pub fn from_order_status(status: OrderStatus) -> Option<Self> {
        match status {
            OrderStatus::Diterima => Some(Self::Diterima),
            OrderStatus::SiapDiambil => Some(Self::SiapDiambil),
            OrderStatus::Diantar => Some(Self::Diantar),
            OrderStatus::Selesai => Some(Self::Selesai),
            _ => None,
        }
    }
}

pub fn urlencoded(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char);
            }
            b' ' => out.push_str("%20"),
            other => {
                use std::fmt::Write;
                let _ = write!(out, "%{other:02X}");
            }
        }
    }
    out
}

pub fn canonical_root_domain() -> String {
    let cfg = laravel::config();
    let raw = cfg.section::<JanjiyanConfig>().root_domain.trim().to_owned();
    let cleaned = raw
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_end_matches('/');
    if cleaned.is_empty() {
        DEFAULT_ROOT_DOMAIN.to_owned()
    } else {
        cleaned.to_owned()
    }
}

pub fn shop_track_url(slug: &str, track_token: &str) -> String {
    format!("https://{slug}.{}/t/{track_token}", canonical_root_domain())
}

pub fn shop_catalog_url(slug: &str) -> String {
    format!("https://{slug}.{}", canonical_root_domain())
}

pub fn customer_opt_in_link(janjiyan_number: &str, order_code: &str) -> String {
    format!(
        "https://wa.me/{janjiyan_number}?text={}",
        urlencoded(&format!("cek {order_code}"))
    )
}

pub fn wa_me_link(phone: &str, text: Option<&str>) -> String {
    let base = format!("https://wa.me/{phone}");
    match text.map(str::trim).filter(|s| !s.is_empty()) {
        Some(t) => format!("{base}?text={}", urlencoded(t)),
        None => base,
    }
}

pub fn summarize_order_items(items: &[OrderItem]) -> String {
    let pair_count = items.len();
    let mut names = BTreeSet::new();
    for item in items {
        for svc in &item.services.0 {
            let trimmed = svc.name.trim();
            if !trimmed.is_empty() {
                names.insert(trimmed.to_owned());
            }
        }
    }
    if names.is_empty() {
        return format!("{pair_count} pasang");
    }
    let list: Vec<String> = names.iter().take(3).cloned().collect();
    let suffix = if names.len() > 3 { ", dll." } else { "" };
    format!("{pair_count} pasang ({}{suffix})", list.join(", "))
}

pub struct CustomerNoticeInput<'a> {
    pub event: CustomerNoticeEvent,
    pub shop_name: &'a str,
    pub shop_slug: &'a str,
    pub customer_name: &'a str,
    pub order_code: &'a str,
    pub track_token: &'a str,
    pub items_summary: &'a str,
    pub total: i32,
    pub pay_status: PayStatus,
    pub est_ready_date: Option<Date>,
    pub include_stop_footer: bool,
}

/// Shared message renderer for both C2 (automated via Janjiyan WA with STOP footer)
/// and C5 (manual via shop's own WA button without STOP footer).
pub fn build_customer_notice_message(input: &CustomerNoticeInput<'_>) -> String {
    let greeting_name = first_name(input.customer_name);
    let track_url = shop_track_url(input.shop_slug, input.track_token);
    let amount = rupiah(i64::from(input.total));
    let pay_tag = if input.pay_status == PayStatus::Lunas {
        "Lunas"
    } else {
        "Belum bayar"
    };

    let mut lines = vec![format!("Halo {greeting_name},")];

    match input.event {
        CustomerNoticeEvent::Diterima => {
            lines.push(format!("Order kamu di {} sudah diterima.", input.shop_name));
            lines.push(format!("Kode: {}", input.order_code));
            lines.push(format!("Layanan: {}", input.items_summary));
            lines.push(format!("Total: {amount}"));
            if let Some(d) = input.est_ready_date {
                lines.push(format!("Estimasi selesai: {}", format_date_id(d)));
            }
            if input.pay_status != PayStatus::Lunas {
                lines.push(format!("Pembayaran QRIS tersedia di link lacak berikut: {track_url}"));
            } else {
                lines.push(format!("Pantau progres sepatu di sini: {track_url}"));
            }
        }
        CustomerNoticeEvent::Lunas => {
            lines.push(format!(
                "Pembayaran untuk order {} di {} sudah lunas.",
                input.order_code, input.shop_name
            ));
            lines.push(format!("Layanan: {}", input.items_summary));
            lines.push(format!("Total dibayar: {amount}"));
            lines.push(format!("Lihat nota dan progres sepatu di sini: {track_url}"));
        }
        CustomerNoticeEvent::SiapDiambil => {
            lines.push(format!(
                "Sepatu kamu untuk order {} di {} sudah siap diambil.",
                input.order_code, input.shop_name
            ));
            lines.push(format!("Layanan: {}", input.items_summary));
            lines.push(format!("Total: {amount} ({pay_tag})"));
            lines.push(format!("Detail order dan nota: {track_url}"));
        }
        CustomerNoticeEvent::Diantar => {
            lines.push(format!(
                "Sepatu kamu untuk order {} dari {} sedang diantar.",
                input.order_code, input.shop_name
            ));
            lines.push(format!("Layanan: {}", input.items_summary));
            lines.push(format!("Total: {amount} ({pay_tag})"));
            lines.push(format!("Detail order: {track_url}"));
        }
        CustomerNoticeEvent::Selesai => {
            lines.push(format!(
                "Order {} di {} sudah selesai. Terima kasih sudah mencuci sepatu di sini.",
                input.order_code, input.shop_name
            ));
            lines.push(format!("Layanan: {}", input.items_summary));
            lines.push(format!("Total: {amount}"));
            lines.push(format!("Lihat nota atau tulis ulasan di sini: {track_url}"));
        }
    }

    if input.include_stop_footer {
        lines.push(STOP_FOOTER.to_owned());
    }

    lines.join("\n")
}

pub fn manual_notice_event_for_order(status: OrderStatus, pay_status: PayStatus) -> CustomerNoticeEvent {
    match status {
        OrderStatus::SiapDiambil => CustomerNoticeEvent::SiapDiambil,
        OrderStatus::Diantar => CustomerNoticeEvent::Diantar,
        OrderStatus::Selesai => CustomerNoticeEvent::Selesai,
        _ if pay_status == PayStatus::Lunas => CustomerNoticeEvent::Lunas,
        _ => CustomerNoticeEvent::Diterima,
    }
}

pub fn build_manual_wa_link(customer_phone: &str, input: &CustomerNoticeInput<'_>) -> String {
    let body = build_customer_notice_message(&CustomerNoticeInput {
        include_stop_footer: false,
        ..*input
    });
    wa_me_link(customer_phone, Some(&body))
}
