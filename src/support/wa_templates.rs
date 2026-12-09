use std::collections::BTreeSet;

use laravel::time::civil::Date;

use crate::config::janjiyan::JanjiyanConfig;
use crate::models::{OrderItem, PayStatus};
use crate::support::format::{format_date_short_id, rupiah};
use crate::support::order_status::OrderStatus;
use crate::support::privacy::first_name;

pub const STOP_FOOTER: &str = "Balas STOP untuk berhenti.";
const DEFAULT_ROOT_DOMAIN: &str = "bebasuhan.com";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CustomerNoticeEvent {
    Diterima,
    Lunas,
    SiapDiambil,
    Diantar,
    Selesai,
}

pub const CUSTOMER_NOTICE_EVENTS: [CustomerNoticeEvent; 5] = [
    CustomerNoticeEvent::Diterima,
    CustomerNoticeEvent::Lunas,
    CustomerNoticeEvent::SiapDiambil,
    CustomerNoticeEvent::Diantar,
    CustomerNoticeEvent::Selesai,
];

/// Events whose text the super-admin may override on the Bebasuhan number (customer notices + pickup reminder).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfficialWaEvent {
    Notice(CustomerNoticeEvent),
    PickupReminder,
}

pub const OFFICIAL_WA_EVENTS: [OfficialWaEvent; 6] = [
    OfficialWaEvent::Notice(CustomerNoticeEvent::Diterima),
    OfficialWaEvent::Notice(CustomerNoticeEvent::Lunas),
    OfficialWaEvent::Notice(CustomerNoticeEvent::SiapDiambil),
    OfficialWaEvent::Notice(CustomerNoticeEvent::Diantar),
    OfficialWaEvent::Notice(CustomerNoticeEvent::Selesai),
    OfficialWaEvent::PickupReminder,
];

pub const DEFAULT_PICKUP_REMINDER_TEMPLATE: &str = "Halo {nama}, pengingat ambil ke-{pengingat_ke} dari {toko}.\nSepatu untuk order {kode} sudah siap diambil selama {hari_siap} hari.\nBiaya simpan berjalan: {biaya_simpan} (total tagihan {total}, {status_bayar}).\nCek detail & jam buka: {link_lacak}";

impl OfficialWaEvent {
    pub fn key(self) -> &'static str {
        match self {
            Self::Notice(event) => event.key(),
            Self::PickupReminder => "pickup_reminder",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Notice(event) => event.label(),
            Self::PickupReminder => "Pengingat belum diambil",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Notice(event) => event.description(),
            Self::PickupReminder => "Pengingat otomatis untuk sepatu siap diambil yang melewati batas hari toko (Pro).",
        }
    }

    pub fn default_template(self) -> &'static str {
        match self {
            Self::Notice(event) => event.default_manual_template(),
            Self::PickupReminder => DEFAULT_PICKUP_REMINDER_TEMPLATE,
        }
    }
}

/// Manual `wa.me` message for an unused stamp-card reward voucher, sent from the customer page.
pub const REWARD_TEMPLATE_KEY: &str = "hadiah_voucher";
pub const DEFAULT_REWARD_TEMPLATE: &str = "Halo {nama}! Kartu stempelmu di {toko} sudah tembus hadiah: *{hadiah}* 🎉\n\nKode voucher: *{kode_voucher}*\nMasukkan kode ini di kolom voucher waktu order berikutnya. Berlaku sampai {berlaku_sampai}, jangan sampai hangus ya.\n\nCek kartu stempelmu: {link_kartu}";

pub struct RewardNoticeInput<'a> {
    pub customer_name: &'a str,
    pub shop_name: &'a str,
    pub reward: &'a str,
    pub voucher_code: &'a str,
    pub valid_until: Option<&'a str>,
    pub card_url: Option<&'a str>,
}

pub fn build_reward_message(template: Option<&str>, input: &RewardNoticeInput<'_>) -> String {
    let vars = [
        ("{nama_lengkap}", full_name(input.customer_name)),
        ("{nama}", first_name(input.customer_name)),
        ("{toko}", input.shop_name.to_owned()),
        ("{hadiah}", input.reward.to_owned()),
        ("{kode_voucher}", input.voucher_code.to_owned()),
        ("{berlaku_sampai}", input.valid_until.unwrap_or("-").to_owned()),
        ("{link_kartu}", input.card_url.unwrap_or("-").to_owned()),
    ];
    fill_template(template.unwrap_or(DEFAULT_REWARD_TEMPLATE), &vars)
}

pub const WA_TEMPLATE_MIN_LEN: usize = 10;
pub const WA_TEMPLATE_MAX_LEN: usize = 1000;

impl CustomerNoticeEvent {
    pub fn key(self) -> &'static str {
        match self {
            Self::Diterima => "diterima",
            Self::Lunas => "lunas",
            Self::SiapDiambil => "siap_diambil",
            Self::Diantar => "diantar",
            Self::Selesai => "selesai",
        }
    }

    pub fn parse(key: &str) -> Option<Self> {
        CUSTOMER_NOTICE_EVENTS.into_iter().find(|e| e.key() == key)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Diterima => "Order diterima",
            Self::Lunas => "Pembayaran lunas",
            Self::SiapDiambil => "Siap diambil",
            Self::Diantar => "Sedang diantar",
            Self::Selesai => "Order selesai",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Diterima => "Saat order baru masuk atau pesanan online diterima.",
            Self::Lunas => "Saat pembayaran tunai dicatat atau bukti QRIS disetujui.",
            Self::SiapDiambil => "Saat sepatu selesai dikerjakan dan siap diambil pelanggan.",
            Self::Diantar => "Saat sepatu sedang dikirim kurir ke alamat pelanggan.",
            Self::Selesai => "Saat order selesai dan mengajak pelanggan mengisi ulasan.",
        }
    }

    pub fn default_manual_template(self) -> &'static str {
        match self {
            Self::Diterima => {
                "Halo {nama},\nOrder kamu di {toko} sudah diterima.\nKode: {kode}\nLayanan: {layanan}\nTotal: {total} ({status_bayar})\nEstimasi selesai: {estimasi}\nCek progres & QRIS di sini: {link_lacak}"
            }
            Self::Lunas => {
                "Halo {nama},\nPembayaran untuk order {kode} di {toko} sudah lunas.\nLayanan: {layanan}\nTotal dibayar: {total}\nLihat nota dan progres sepatu di sini: {link_lacak}"
            }
            Self::SiapDiambil => {
                "Halo {nama},\nSepatu kamu untuk order {kode} di {toko} sudah siap diambil.\nLayanan: {layanan}\nTotal: {total} ({status_bayar})\nDetail order dan nota: {link_lacak}"
            }
            Self::Diantar => {
                "Halo {nama},\nSepatu kamu untuk order {kode} dari {toko} sedang diantar.\nLayanan: {layanan}\nTotal: {total} ({status_bayar})\nDetail order: {link_lacak}"
            }
            Self::Selesai => {
                "Halo {nama},\nOrder {kode} di {toko} sudah selesai. Terima kasih sudah mencuci sepatu di sini.\nLayanan: {layanan}\nTotal: {total}\nLihat nota atau tulis ulasan di sini: {link_lacak}"
            }
        }
    }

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

/// Shared message renderer for both C2 (automated via Bebasuhan WA with STOP footer)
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
                lines.push(format!("Estimasi selesai: {}", format_date_short_id(d)));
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

pub fn build_manual_wa_link(
    customer_phone: &str,
    input: &CustomerNoticeInput<'_>,
    templates: &ManualTemplates,
) -> String {
    let input = CustomerNoticeInput {
        include_stop_footer: false,
        ..*input
    };
    let body = match templates.get(input.event) {
        Some(custom) => render_custom_notice(custom, &input, &templates.timezone),
        None => build_customer_notice_message(&input),
    };
    wa_me_link(customer_phone, Some(&body))
}

/// Shop overrides for manual `wa.me` notices (PRD C5). Never used on the automated Bebasuhan number.
#[derive(Clone, Debug, Default)]
pub struct ManualTemplates {
    pub templates: std::collections::HashMap<&'static str, String>,
    pub reward: Option<String>,
    pub timezone: String,
}

impl ManualTemplates {
    pub async fn load(shop: &crate::models::Shop) -> laravel::Result<Self> {
        let rows = crate::models::ShopWaTemplate::query()
            .filter(crate::models::ShopWaTemplate::shop_id.eq(shop.id))
            .get()
            .await?;
        let mut out = Self {
            timezone: shop.timezone.clone(),
            ..Self::default()
        };
        for r in rows {
            let Some(tpl) = r.template.filter(|t| !t.trim().is_empty()) else {
                continue;
            };
            if r.event == REWARD_TEMPLATE_KEY {
                out.reward = Some(tpl);
            } else if let Some(event) = CustomerNoticeEvent::parse(&r.event) {
                out.templates.insert(event.key(), tpl);
            }
        }
        Ok(out)
    }

    pub fn get(&self, event: CustomerNoticeEvent) -> Option<&str> {
        self.templates.get(event.key()).map(String::as_str)
    }
}

pub fn time_greeting_period(timezone: &str) -> &'static str {
    let hour = laravel::now().in_tz(timezone).map_or(10, |z| z.hour());
    match hour {
        4..=10 => "pagi",
        11..=14 => "siang",
        15..=17 => "sore",
        _ => "malam",
    }
}

pub fn strip_stop_footer(raw: &str) -> String {
    raw.replace("\r\n", "\n")
        .split('\n')
        .filter(|line| !line.trim().eq_ignore_ascii_case(STOP_FOOTER))
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_owned()
}

fn collapse_blank_lines(text: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    let mut blanks = 0;
    for line in text.split('\n') {
        let line = line.trim_end();
        if line.is_empty() {
            blanks += 1;
            if blanks > 1 {
                continue;
            }
        } else {
            blanks = 0;
        }
        out.push(line);
    }
    out.join("\n").trim().to_owned()
}

pub fn render_custom_notice(template: &str, input: &CustomerNoticeInput<'_>, timezone: &str) -> String {
    let vars = [
        ("{nama_lengkap}", full_name(input.customer_name)),
        ("{nama}", first_name(input.customer_name)),
        ("{salam_waktu}", time_greeting_period(timezone).to_owned()),
        ("{toko}", input.shop_name.to_owned()),
        ("{kode}", input.order_code.to_owned()),
        ("{layanan}", input.items_summary.to_owned()),
        ("{total}", rupiah(i64::from(input.total))),
        ("{status_bayar}", pay_status_label(input.pay_status).to_owned()),
        (
            "{estimasi}",
            input
                .est_ready_date
                .map_or_else(|| "-".to_owned(), format_date_short_id),
        ),
        ("{link_lacak}", shop_track_url(input.shop_slug, input.track_token)),
    ];
    fill_template(template, &vars)
}

/// Official C2 notice: the super-admin template when set, otherwise the system text; always ends with the STOP footer.
pub fn build_official_notice_message(input: &CustomerNoticeInput<'_>, custom: Option<&str>, timezone: &str) -> String {
    match custom {
        Some(template) => format!("{}\n{STOP_FOOTER}", render_custom_notice(template, input, timezone)),
        None => build_customer_notice_message(&CustomerNoticeInput {
            include_stop_footer: true,
            ..*input
        }),
    }
}

pub fn fill_template(template: &str, vars: &[(&str, String)]) -> String {
    let mut out = strip_stop_footer(template);
    for (key, val) in vars {
        out = out.replace(key, val);
    }
    collapse_blank_lines(&out)
}

pub fn full_name(customer_name: &str) -> String {
    match customer_name.trim() {
        "" => first_name(customer_name),
        name => name.to_owned(),
    }
}

pub fn pay_status_label(pay_status: PayStatus) -> &'static str {
    if pay_status == PayStatus::Lunas {
        "Lunas"
    } else {
        "Belum bayar"
    }
}

/// Normalize editor input: empty or identical to the default means "use default" (`None`).
pub fn normalize_shop_template_input(default: &str, raw: &str) -> Option<String> {
    let trimmed = raw.replace("\r\n", "\n").trim().to_owned();
    if trimmed.is_empty() || trimmed == default.trim() {
        None
    } else {
        Some(trimmed)
    }
}

pub fn validate_manual_template(template: Option<&str>) -> Option<String> {
    let t = template?;
    let len = t.chars().count();
    if !(WA_TEMPLATE_MIN_LEN..=WA_TEMPLATE_MAX_LEN).contains(&len) {
        return Some(format!(
            "Template harus {WA_TEMPLATE_MIN_LEN} sampai {WA_TEMPLATE_MAX_LEN} karakter."
        ));
    }
    None
}

/// Official editor input: the STOP footer is added on send, so a pasted one is dropped; default text means `None`.
pub fn normalize_official_template_input(event: OfficialWaEvent, raw: &str) -> Option<String> {
    let cleaned = strip_stop_footer(raw);
    if cleaned.is_empty() || cleaned == event.default_template().trim() {
        None
    } else {
        Some(cleaned)
    }
}

pub fn validate_official_template(template: Option<&str>) -> Option<String> {
    if let Some(msg) = validate_manual_template(template) {
        return Some(msg);
    }
    let t = template?;
    if !t.contains("{kode}") && !t.contains("{link_lacak}") {
        return Some("Template WA resmi wajib menyertakan {kode} atau {link_lacak} agar setiap pesan unik.".to_owned());
    }
    let lower = t.to_lowercase();
    if lower.contains("http://") || lower.contains("https://") {
        return Some(
            "Template WA resmi tidak boleh berisi link manual (http/https). Gunakan variabel {link_lacak}.".to_owned(),
        );
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn official_templates_need_a_unique_token_and_no_manual_links() {
        assert_eq!(validate_official_template(None), None);
        assert_eq!(
            validate_official_template(Some("Halo {nama}, order {kode} siap.")),
            None
        );
        assert!(validate_official_template(Some("Halo {nama}, sepatu siap.")).is_some());
        assert!(validate_official_template(Some("Order {kode} cek HTTPS://contoh.id")).is_some());
        assert!(validate_official_template(Some("{kode}")).is_some());
    }

    #[test]
    fn official_input_drops_stop_footer_and_default_text() {
        let reminder = OfficialWaEvent::PickupReminder;
        assert_eq!(normalize_official_template_input(reminder, "  "), None);
        assert_eq!(
            normalize_official_template_input(
                reminder,
                &format!("{DEFAULT_PICKUP_REMINDER_TEMPLATE}\r\n{STOP_FOOTER}")
            ),
            None
        );
        assert_eq!(
            normalize_official_template_input(reminder, &format!("Ambil {{kode}} ya\n{STOP_FOOTER}")),
            Some("Ambil {kode} ya".to_owned())
        );
    }
}
