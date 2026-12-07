use std::collections::HashMap;

use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::Value;

use crate::models::{AuditLog, Order, OrderStatusLog, User};
use crate::support::format::{format_date_id, format_datetime_tz, local_date, rupiah};
use crate::support::order_status::OrderStatus;
use crate::support::tenant::ShopScope;

pub const CATEGORIES: [(&str, &str); 6] = [
    ("semua", "Semua"),
    ("status", "Status"),
    ("harga", "Harga"),
    ("bayar", "Pembayaran"),
    ("pengaturan", "Pengaturan"),
    ("staf", "Staf"),
];

pub fn category_label(key: &str) -> &'static str {
    CATEGORIES
        .iter()
        .find(|(k, _)| *k == key)
        .map_or("Pengaturan", |(_, l)| l)
}

#[derive(Clone, Debug, Serialize)]
pub struct ActivityEntry {
    pub id: String,
    pub category: &'static str,
    pub category_label: &'static str,
    pub action: String,
    pub actor_name: String,
    pub summary: String,
    pub detail: Option<String>,
    pub created_at_label: String,
    #[serde(skip)]
    pub created_at: Timestamp,
}

pub fn category_for_audit_action(action: &str) -> &'static str {
    match action {
        "order.price_change" => "harga",
        "order.cancel" => "status",
        a if a.starts_with("payment.") => "bayar",
        a if a.starts_with("staff.") => "staf",
        _ => "pengaturan",
    }
}

fn setting_label(field: &str) -> &str {
    match field {
        "opening_hours" | "openingHours" => "jam buka",
        "timezone" => "zona waktu",
        "qris_static" | "qrisStatic" => "QRIS",
        "maps_url" | "mapsUrl" => "link Google Maps",
        "google_place_id" | "googlePlaceId" => "Place ID Maps",
        "description" => "deskripsi toko",
        "logo" => "logo toko",
        "banner" => "banner toko",
        "name" => "nama toko",
        "accent_color" => "warna toko",
        "address" => "alamat",
        "whatsapp" => "nomor WA toko",
        "instagram" => "Instagram",
        "tiktok" => "TikTok",
        "order_prefix" | "orderPrefix" => "prefix kode order",
        "warranty_days" | "warrantyDays" => "masa garansi",
        "pickup_reminder_days" | "pickupReminderDays" => "pengingat ambil",
        "storage_fee_start_days" | "storageFeeStartDays" => "hari mulai biaya simpan",
        "storage_fee_per_day" | "storageFeePerDay" => "biaya simpan per hari",
        other => other,
    }
}

fn meta_str<'a>(m: &'a Value, keys: &[&str]) -> Option<&'a str> {
    keys.iter()
        .find_map(|k| m.get(*k).and_then(Value::as_str))
        .filter(|s| !s.is_empty())
}

fn meta_num(m: &Value, keys: &[&str]) -> Option<i64> {
    keys.iter().find_map(|k| m.get(*k).and_then(Value::as_i64))
}

fn status_label(key: &str) -> String {
    OrderStatus::parse(key).map_or_else(|| key.to_owned(), |s| s.default_label().to_owned())
}

pub fn format_audit_entry(action: &str, meta: Option<&Value>) -> (String, Option<String>) {
    let empty = Value::Null;
    let m = meta.unwrap_or(&empty);
    let code = meta_str(m, &["code"])
        .map(|c| format!(" order {c}"))
        .unwrap_or_default();
    let name = meta_str(m, &["name"]).map(|n| format!(" {n}")).unwrap_or_default();
    let email = meta_str(m, &["email"]);
    let branch_detail = meta_str(m, &["branchName", "branch_name"]).map(|b| format!("Cabang {b}"));
    let total = meta_num(m, &["total"]).map(|t| format!("Total {}", rupiah(t)));
    let reason = meta_str(m, &["reason"]).map(|r| format!("Alasan: {r}"));

    match action {
        "payment.confirm" => (format!("Konfirmasi bayar lunas{code}"), total),
        "payment.confirm_cash" => (format!("Konfirmasi bayar tunai{code}"), total),
        "payment.reject_proof" => (format!("Tolak bukti bayar{code}"), reason),
        "order.price_change" => {
            let old = meta_num(m, &["oldSubtotal", "old_subtotal"]).map(rupiah);
            let new = meta_num(m, &["newSubtotal", "new_subtotal"]).map(rupiah);
            let mut parts = Vec::new();
            if let (Some(o), Some(n)) = (old, new) {
                parts.push(format!("{o} -> {n}"));
            }
            if let Some(r) = meta_str(m, &["reason"]) {
                parts.push(r.to_owned());
            }
            (
                format!("Ubah harga{code}"),
                (!parts.is_empty()).then(|| parts.join(" · ")),
            )
        }
        "order.cancel" => (
            if code.is_empty() {
                "Batalkan order".to_owned()
            } else {
                format!("Batalkan{code}")
            },
            meta_str(m, &["fromStatus", "from_status"]).map(|s| format!("Dari tahap {}", status_label(s))),
        ),
        "settings.update" => {
            let fields: Vec<&str> = m
                .get("fields")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).map(setting_label).collect())
                .unwrap_or_default();
            (
                "Ubah pengaturan toko".to_owned(),
                (!fields.is_empty()).then(|| format!("Bagian: {}", fields.join(", "))),
            )
        }
        "service.create" => (format!("Tambah layanan{name}"), meta_num(m, &["price"]).map(rupiah)),
        "service.update" => (format!("Ubah layanan{name}"), meta_num(m, &["price"]).map(rupiah)),
        "service.delete" => (format!("Hapus layanan{name}"), None),
        "stage.update" => ("Ubah tahap status order".to_owned(), None),
        "wa_template.update" => ("Ubah template WA manual".to_owned(), None),
        "zone.create" => (
            format!("Tambah zona pickup{name}"),
            meta_num(m, &["fee"]).map(|f| format!("Ongkir {}", rupiah(f))),
        ),
        "zone.update" => (
            format!("Ubah zona pickup{name}"),
            meta_num(m, &["fee"]).map(|f| format!("Ongkir {}", rupiah(f))),
        ),
        "zone.delete" => (format!("Hapus zona pickup{name}"), None),
        "branch.create" => (format!("Tambah cabang{name}"), None),
        "branch.update" => (format!("Ubah data cabang{name}"), None),
        "branch.delete" => (format!("Hapus cabang{name}"), None),
        "staff.invite" => (
            format!("Undang staf{}", email.map(|e| format!(" {e}")).unwrap_or_default()),
            branch_detail,
        ),
        "staff.revoke_invite" => (
            format!(
                "Batalkan undangan staf{}",
                email.map(|e| format!(" {e}")).unwrap_or_default()
            ),
            None,
        ),
        "staff.accept_invite" => (
            format!("Staf bergabung{}", email.map(|e| format!(" ({e})")).unwrap_or_default()),
            branch_detail,
        ),
        "staff.remove" => (format!("Hapus akses staf{name}"), email.map(str::to_owned)),
        "staff.update_access" => (
            format!("Ubah akses staf{name}"),
            Some(branch_detail.unwrap_or_else(|| "Semua cabang".to_owned())),
        ),
        "admin.invoice_activate" => (
            format!(
                "Langganan Pro aktif{}",
                meta_str(m, &["number"])
                    .map(|n| format!(" (tagihan {n})"))
                    .unwrap_or_default()
            ),
            // shortcut: WIB for the date; off by a day only for an end time near midnight in WITA/WIT.
            meta_str(m, &["proUntil"])
                .and_then(|p| p.parse::<Timestamp>().ok())
                .map(|t| format!("Sampai {}", format_date_id(local_date(t, "Asia/Jakarta")))),
        ),
        "admin.invoice_reject" => (
            format!(
                "Tagihan Pro ditolak{}",
                meta_str(m, &["number"]).map(|n| format!(" ({n})")).unwrap_or_default()
            ),
            reason,
        ),
        "admin.pro_manual" => (
            if meta_str(m, &["change"]) == Some("nonaktifkan") {
                "Pro dinonaktifkan oleh Bebasuhan".to_owned()
            } else {
                "Pro diperpanjang oleh Bebasuhan".to_owned()
            },
            reason,
        ),
        "admin.shop_suspend" => ("Toko ditangguhkan oleh Bebasuhan".to_owned(), reason),
        "plan.expired" => (
            "Masa Pro habis, toko kembali ke paket Gratis".to_owned(),
            Some("Data tetap tersimpan. Perpanjang di Paket & tagihan.".to_owned()),
        ),
        "admin.shop_unsuspend" => ("Toko diaktifkan lagi oleh Bebasuhan".to_owned(), None),
        other => (other.to_owned(), None),
    }
}

/// Unified owner-only, Pro-only change history from `audit_logs` and `order_status_logs` (PRD D6).
pub async fn list_feed(scope: &ShopScope, category: &str, limit: usize) -> laravel::Result<Vec<ActivityEntry>> {
    scope.require_owner()?;
    if !scope.shop.is_pro() {
        return Err(laravel::abort(403));
    }
    let tz = scope.shop.timezone.as_str();

    let audit_rows = AuditLog::for_shop(scope)
        .with(AuditLog::actor)
        .order_by(AuditLog::created_at.desc())
        .order_by(AuditLog::id.desc())
        .limit((limit * 2) as u64)
        .get()
        .await?;

    let mut entries = Vec::new();
    for row in audit_rows {
        let cat = category_for_audit_action(&row.action);
        if category != "semua" && category != cat {
            continue;
        }
        let (summary, detail) = format_audit_entry(&row.action, row.meta.as_ref());
        let actor_name = if row.action.starts_with("admin.") {
            "Tim Bebasuhan".to_owned()
        } else {
            row.actor
                .as_ref()
                .map_or_else(|| "Sistem".to_owned(), |u| u.name.clone())
        };
        entries.push(ActivityEntry {
            id: format!("audit-{}", row.id),
            category: cat,
            category_label: category_label(cat),
            action: row.action.clone(),
            actor_name,
            summary,
            detail,
            created_at_label: format_datetime_tz(row.created_at, tz),
            created_at: row.created_at,
        });
    }

    if category == "semua" || category == "status" {
        let logs = OrderStatusLog::query()
            .filter(OrderStatusLog::shop_id.eq(scope.shop_id))
            .order_by(OrderStatusLog::created_at.desc())
            .order_by(OrderStatusLog::id.desc())
            .limit(limit as u64)
            .get()
            .await?;
        let order_ids: Vec<u64> = logs.iter().map(|l| l.order_id).collect();
        let user_ids: Vec<u64> = logs.iter().filter_map(|l| l.user_id).collect();
        let codes: HashMap<u64, String> = if order_ids.is_empty() {
            HashMap::new()
        } else {
            Order::query()
                .filter(Order::shop_id.eq(scope.shop_id) & Order::id.is_in(order_ids))
                .get()
                .await?
                .into_iter()
                .map(|o| (o.id, o.code))
                .collect()
        };
        let names: HashMap<u64, String> = if user_ids.is_empty() {
            HashMap::new()
        } else {
            User::query()
                .filter(User::id.is_in(user_ids))
                .get()
                .await?
                .into_iter()
                .map(|u| (u.id, u.name))
                .collect()
        };
        for log in logs {
            let Some(code) = codes.get(&log.order_id) else { continue };
            let from = log
                .from_status
                .map(|s| format!("{} -> ", s.default_label()))
                .unwrap_or_default();
            entries.push(ActivityEntry {
                id: format!("status-{}", log.id),
                category: "status",
                category_label: "Status",
                action: "order.status_change".to_owned(),
                actor_name: log
                    .user_id
                    .and_then(|id| names.get(&id).cloned())
                    .unwrap_or_else(|| "Pelanggan (order online)".to_owned()),
                summary: format!("Status order {code}: {from}{}", log.to_status.default_label()),
                detail: log.note.clone(),
                created_at_label: format_datetime_tz(log.created_at, tz),
                created_at: log.created_at,
            });
        }
    }

    entries.sort_by(|a, b| b.created_at.cmp(&a.created_at).then_with(|| b.id.cmp(&a.id)));
    entries.truncate(limit);
    Ok(entries)
}
