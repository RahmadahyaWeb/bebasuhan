use std::collections::HashMap;

use laravel::db::{self, col};
use laravel::model::{create, update};
use laravel::time::{Dates, Timestamp, ToSpan};
use serde_json::{Value, json};

use crate::actions::billing::period_label;
use crate::actions::wa_failover::{switch_wa_to_backup, switch_wa_to_primary};
use crate::actions::wa_owner::{OwnerProEvent, notify_owner_pro_notice};
use crate::models::{
    AuditLog, InvoiceStatus, Plan, PlatformSetting, PlatformWaTemplate, ProPeriod, Shop, ShopMember, ShopRole,
    SubscriptionPayment, User, WaMessage, WaMessageStatus, WaSlot, WebhookLog,
};
use crate::support::format::{format_date_id, local_date};
use crate::support::wa_templates::OfficialWaEvent;

/// Times on the admin panel are shown in WITA, where the platform is run.
pub const ADMIN_TZ: &str = "Asia/Makassar";
pub const MAX_WA_HOURLY: i32 = 1_000;
pub const MAX_WA_DAILY: i32 = 10_000;

/// New Pro end: 1 or 12 months after the old end, or after now when Pro already ran out (PRD F1).
/// Computed in UTC like the Next app; month ends clamp (31 Jan + 1 month = 28/29 Feb).
pub fn extend_pro_until(current: Option<Timestamp>, period: ProPeriod, now: Timestamp) -> Timestamp {
    let base = current.filter(|until| *until > now).unwrap_or(now);
    let months = match period {
        ProPeriod::Bulanan => 1,
        ProPeriod::Tahunan => 12,
    };
    base.in_tz("UTC")
        .expect("UTC is always a known zone")
        .plus(months.months())
        .timestamp()
}

/// Reasons shown to owners and kept in the audit log: 3 to 255 characters.
pub fn reason_of(raw: &str) -> Result<String, String> {
    let reason = raw.trim();
    let len = reason.chars().count();
    if !(3..=255).contains(&len) {
        return Err("Tulis alasan (3 sampai 255 karakter).".to_owned());
    }
    Ok(reason.to_owned())
}

/// Sender shown as 0812****1234: enough to match a complaint without spreading full numbers around.
pub fn mask_phone(raw: Option<&str>) -> String {
    let digits: String = raw.unwrap_or_default().chars().filter(char::is_ascii_digit).collect();
    if digits.len() < 8 {
        return if digits.is_empty() {
            "-".to_owned()
        } else {
            "****".to_owned()
        };
    }
    let local = match digits.strip_prefix("62") {
        Some(rest) => format!("0{rest}"),
        None => digits,
    };
    format!("{}****{}", &local[..4], &local[local.len() - 4..])
}

/// Every super-admin action lands in audit_logs (PRD 4.5); platform-wide ones have no shop.
pub async fn record(
    admin: &User,
    shop_id: Option<u64>,
    action: &str,
    target_type: &str,
    target_id: impl ToString,
    meta: Option<Value>,
) -> laravel::Result<AuditLog> {
    create!(AuditLog {
        shop_id,
        actor_user_id: Some(admin.id),
        action: action.to_owned(),
        target_type: target_type.to_owned(),
        target_id: target_id.to_string(),
        meta,
        created_at: laravel::now(),
    })
    .await
}

pub struct AdminShopRow {
    pub shop: Shop,
    pub branch_count: usize,
    pub orders_this_month: i64,
}

#[derive(db::FromRow)]
struct UsageRow {
    shop_id: u64,
    period: String,
    n: i32,
}

/// All shops, newest first, with branches and this month's orders in each shop's own timezone.
pub async fn list_shops() -> laravel::Result<Vec<AdminShopRow>> {
    let now: Timestamp = laravel::now().into();
    let shops = Shop::query()
        .order_by(Shop::created_at.desc())
        .order_by(Shop::id.desc())
        .get()
        .await?;
    let mut branches: HashMap<u64, usize> = HashMap::new();
    for shop_id in db::table("branches").pluck::<u64>("shop_id").await? {
        *branches.entry(shop_id).or_default() += 1;
    }
    let usage: Vec<UsageRow> = db::table("usage_counters")
        .select(["shop_id", "period", "n"])
        .get()
        .await?;

    Ok(shops
        .into_iter()
        .map(|shop| {
            let date = local_date(now, &shop.timezone);
            let period = format!("{:04}-{:02}", date.year(), date.month());
            let orders_this_month = usage
                .iter()
                .filter(|u| u.shop_id == shop.id && u.period == period)
                .map(|u| i64::from(u.n))
                .sum();
            AdminShopRow {
                branch_count: branches.get(&shop.id).copied().unwrap_or(0),
                orders_this_month,
                shop,
            }
        })
        .collect())
}

pub struct AdminShopDetail {
    pub shop: Shop,
    pub owners: Vec<User>,
    pub invoices: Vec<SubscriptionPayment>,
    pub branch_count: usize,
}

pub async fn shop_detail(shop_id: u64) -> laravel::Result<Option<AdminShopDetail>> {
    let Some(shop) = Shop::find(shop_id).await? else {
        return Ok(None);
    };
    let owners = ShopMember::query()
        .filter(ShopMember::shop_id.eq(shop_id) & ShopMember::role.eq(ShopRole::Owner))
        .with(ShopMember::user)
        .get()
        .await?
        .into_iter()
        .map(|m| (*m.user).clone())
        .collect();
    let invoices = SubscriptionPayment::query()
        .filter(SubscriptionPayment::shop_id.eq(shop_id))
        .order_by(SubscriptionPayment::created_at.desc())
        .order_by(SubscriptionPayment::id.desc())
        .limit(10)
        .get()
        .await?;
    let branch_count = db::table("branches").filter(col("shop_id").eq(shop_id)).count().await? as usize;
    Ok(Some(AdminShopDetail {
        shop,
        owners,
        invoices,
        branch_count,
    }))
}

/// Closes the dashboard, staff access, storefront and online orders. Tracking links keep working.
pub async fn suspend_shop(admin: &User, shop_id: u64, raw_reason: &str) -> laravel::Result<Option<Result<(), String>>> {
    let reason = match reason_of(raw_reason) {
        Ok(r) => r,
        Err(msg) => return Ok(Some(Err(msg))),
    };
    db::transaction(async |_| {
        let Some(mut shop) = Shop::query()
            .filter(Shop::id.eq(shop_id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(None);
        };
        update!(shop {
            suspended_at: Some(Timestamp::from(laravel::now())),
            suspend_reason: Some(reason.clone()),
        })
        .await?;
        record(
            admin,
            Some(shop_id),
            "admin.shop_suspend",
            "shop",
            shop_id,
            Some(json!({ "reason": reason })),
        )
        .await?;
        Ok(Some(Ok(())))
    })
    .await
}

pub async fn unsuspend_shop(admin: &User, shop_id: u64) -> laravel::Result<bool> {
    db::transaction(async |_| {
        let Some(mut shop) = Shop::query()
            .filter(Shop::id.eq(shop_id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(false);
        };
        update!(shop {
            suspended_at: None::<Timestamp>,
            suspend_reason: None::<String>,
        })
        .await?;
        record(admin, Some(shop_id), "admin.shop_unsuspend", "shop", shop_id, None).await?;
        Ok(true)
    })
    .await
}

pub struct ProGrant {
    pub from: Option<Timestamp>,
    pub pro_until: Timestamp,
    pub owner_notified: bool,
}

/// Extends Pro on the locked shop row and queues the owner's WA notice inside the caller's transaction.
async fn grant_pro(shop_id: u64, period: ProPeriod, now: Timestamp) -> laravel::Result<Option<ProGrant>> {
    let Some(mut shop) = Shop::query()
        .filter(Shop::id.eq(shop_id))
        .lock_for_update()
        .first()
        .await?
    else {
        return Ok(None);
    };
    let from = shop.pro_until;
    let pro_until = extend_pro_until(from, period, now);
    update!(shop {
        plan: Plan::Pro,
        pro_until: Some(pro_until),
        pro_period: Some(period),
    })
    .await?;
    let label = format_date_id(local_date(pro_until, &shop.timezone));
    let notice = notify_owner_pro_notice(shop_id, OwnerProEvent::Activated, &label).await?;
    Ok(Some(ProGrant {
        from,
        pro_until,
        owner_notified: notice.is_some(),
    }))
}

pub struct PendingInvoice {
    pub invoice: SubscriptionPayment,
    pub shop: Shop,
}

/// Oldest proof first, so nobody waits longest (PRD R5).
pub async fn pending_invoices() -> laravel::Result<Vec<PendingInvoice>> {
    Ok(SubscriptionPayment::query()
        .filter(SubscriptionPayment::status.eq(InvoiceStatus::MenungguVerifikasi))
        .with(SubscriptionPayment::shop)
        .order_by(SubscriptionPayment::proof_uploaded_at.asc())
        .order_by(SubscriptionPayment::id.asc())
        .get()
        .await?
        .into_iter()
        .map(|invoice| PendingInvoice {
            shop: (*invoice.shop).clone(),
            invoice,
        })
        .collect())
}

pub async fn pending_invoice_count() -> laravel::Result<u64> {
    SubscriptionPayment::query()
        .filter(SubscriptionPayment::status.eq(InvoiceStatus::MenungguVerifikasi))
        .count()
        .await
}

const NOT_PENDING: &str = "Tagihan ini tidak sedang menunggu verifikasi.";

/// Approve: only a menunggu_verifikasi invoice, under its row lock, so a double click extends once.
pub async fn activate_invoice(admin: &User, invoice_id: u64) -> laravel::Result<Result<ProGrant, String>> {
    db::transaction(async |_| {
        let Some(mut inv) = SubscriptionPayment::query()
            .filter(SubscriptionPayment::id.eq(invoice_id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(Err(NOT_PENDING.to_owned()));
        };
        if inv.status != InvoiceStatus::MenungguVerifikasi {
            return Ok(Err(NOT_PENDING.to_owned()));
        }
        let now: Timestamp = laravel::now().into();
        let Some(grant) = grant_pro(inv.shop_id, inv.period, now).await? else {
            return Ok(Err("Toko tidak ditemukan.".to_owned()));
        };
        update!(inv {
            status: InvoiceStatus::Aktif,
            verified_by: Some(admin.id),
            verified_at: Some(now),
        })
        .await?;
        record(
            admin,
            Some(inv.shop_id),
            "admin.invoice_activate",
            "invoice",
            inv.id,
            Some(json!({
                "number": inv.number,
                "total": inv.total,
                "period": period_key(inv.period),
                "from": grant.from.map(|t| t.to_string()),
                "proUntil": grant.pro_until.to_string(),
            })),
        )
        .await?;
        Ok(Ok(grant))
    })
    .await
}

pub async fn reject_invoice(admin: &User, invoice_id: u64, raw_reason: &str) -> laravel::Result<Result<(), String>> {
    let reason = match reason_of(raw_reason) {
        Ok(r) => r,
        Err(msg) => return Ok(Err(msg)),
    };
    db::transaction(async |_| {
        let Some(mut inv) = SubscriptionPayment::query()
            .filter(SubscriptionPayment::id.eq(invoice_id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(Err(NOT_PENDING.to_owned()));
        };
        if inv.status != InvoiceStatus::MenungguVerifikasi {
            return Ok(Err(NOT_PENDING.to_owned()));
        }
        update!(inv {
            status: InvoiceStatus::Ditolak,
            reject_reason: Some(reason.clone()),
            verified_by: Some(admin.id),
            verified_at: Some(Timestamp::from(laravel::now())),
        })
        .await?;
        record(
            admin,
            Some(inv.shop_id),
            "admin.invoice_reject",
            "invoice",
            inv.id,
            Some(json!({ "number": inv.number, "reason": reason })),
        )
        .await?;
        Ok(Ok(()))
    })
    .await
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ManualProChange {
    ExtendMonth,
    ExtendYear,
    Revoke,
}

impl ManualProChange {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "perpanjang_bulan" => Some(Self::ExtendMonth),
            "perpanjang_tahun" => Some(Self::ExtendYear),
            "nonaktifkan" => Some(Self::Revoke),
            _ => None,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::ExtendMonth => "perpanjang_bulan",
            Self::ExtendYear => "perpanjang_tahun",
            Self::Revoke => "nonaktifkan",
        }
    }
}

/// Pro without an invoice (promo, compensation) or switched off, always with a reason (PRD F1).
pub async fn change_pro(
    admin: &User,
    shop_id: u64,
    raw_change: &str,
    raw_reason: &str,
) -> laravel::Result<Option<Result<(), String>>> {
    let Some(change) = ManualProChange::parse(raw_change) else {
        return Ok(Some(Err("Pilihan tidak dikenal.".to_owned())));
    };
    let reason = match reason_of(raw_reason) {
        Ok(r) => r,
        Err(msg) => return Ok(Some(Err(msg))),
    };
    db::transaction(async |_| {
        let now: Timestamp = laravel::now().into();
        let mut meta = match change {
            ManualProChange::Revoke => {
                let Some(mut shop) = Shop::query()
                    .filter(Shop::id.eq(shop_id))
                    .lock_for_update()
                    .first()
                    .await?
                else {
                    return Ok(None);
                };
                let from = shop.pro_until;
                // pro_until = now keeps data and starts the 30-order limit next month, same as a natural expiry.
                update!(shop {
                    plan: Plan::Gratis,
                    pro_until: Some(now),
                })
                .await?;
                json!({ "from": from.map(|t| t.to_string()) })
            }
            ManualProChange::ExtendMonth | ManualProChange::ExtendYear => {
                let period = if change == ManualProChange::ExtendYear {
                    ProPeriod::Tahunan
                } else {
                    ProPeriod::Bulanan
                };
                let Some(grant) = grant_pro(shop_id, period, now).await? else {
                    return Ok(None);
                };
                json!({ "from": grant.from.map(|t| t.to_string()), "proUntil": grant.pro_until.to_string() })
            }
        };
        meta["reason"] = json!(reason);
        meta["change"] = json!(change.key());
        record(admin, Some(shop_id), "admin.pro_manual", "shop", shop_id, Some(meta)).await?;
        Ok(Some(Ok(())))
    })
    .await
}

fn period_key(period: ProPeriod) -> &'static str {
    match period {
        ProPeriod::Bulanan => "bulanan",
        ProPeriod::Tahunan => "tahunan",
    }
}

pub fn period_name(period: Option<ProPeriod>) -> Option<&'static str> {
    period.map(period_label)
}

pub struct AdminAuditRow {
    pub log: AuditLog,
    pub shop_name: Option<String>,
    pub actor_name: Option<String>,
}

pub async fn admin_audit(limit: u64) -> laravel::Result<Vec<AdminAuditRow>> {
    let logs = AuditLog::query()
        .filter(AuditLog::action.starts_with("admin."))
        .with(AuditLog::actor)
        .with(AuditLog::shop)
        .order_by(AuditLog::created_at.desc())
        .order_by(AuditLog::id.desc())
        .limit(limit)
        .get()
        .await?;
    Ok(logs
        .into_iter()
        .map(|log| AdminAuditRow {
            shop_name: log.shop.as_ref().map(|s| s.name.clone()),
            actor_name: log.actor.as_ref().map(|u| u.name.clone()),
            log,
        })
        .collect())
}

pub struct WaQueueHealth {
    pub queued: u64,
    pub failed: u64,
    pub sent_24h: u64,
    pub failed_24h: u64,
}

pub struct WebhookRow {
    pub log: WebhookLog,
    pub sender: String,
    pub message: String,
}

pub struct WaPanel {
    pub settings: PlatformSetting,
    pub queue: WaQueueHealth,
    pub logs: Vec<WebhookRow>,
}

/// Fonnte device status, queue health and the latest incoming webhooks (PRD F2, 4.3 #8).
pub async fn wa_panel() -> laravel::Result<WaPanel> {
    let settings = PlatformSetting::singleton().await?;
    let since: Timestamp = (laravel::now() - 24.hours()).into();
    let queue = WaQueueHealth {
        queued: WaMessage::query()
            .filter(WaMessage::status.eq(WaMessageStatus::Queued))
            .count()
            .await?,
        failed: WaMessage::query()
            .filter(WaMessage::status.eq(WaMessageStatus::Failed))
            .count()
            .await?,
        sent_24h: WaMessage::query()
            .filter(WaMessage::status.eq(WaMessageStatus::Sent) & WaMessage::sent_at.ge(since))
            .count()
            .await?,
        failed_24h: WaMessage::query()
            .filter(WaMessage::status.eq(WaMessageStatus::Failed) & WaMessage::created_at.ge(since))
            .count()
            .await?,
    };
    let logs = WebhookLog::query()
        .order_by(WebhookLog::created_at.desc())
        .order_by(WebhookLog::id.desc())
        .limit(50)
        .get()
        .await?
        .into_iter()
        .map(|log| WebhookRow {
            sender: mask_phone(log.payload.get("sender").and_then(Value::as_str)),
            message: log
                .payload
                .get("message")
                .and_then(Value::as_str)
                .map(|m| m.chars().take(80).collect())
                .unwrap_or_default(),
            log,
        })
        .collect();
    Ok(WaPanel { settings, queue, logs })
}

/// Manual switch between the main and backup Fonnte numbers (PRD 4.4, R2).
pub async fn switch_wa_slot(admin: &User, raw_slot: &str) -> laravel::Result<Result<PlatformSetting, String>> {
    let slot = match raw_slot {
        "primary" => WaSlot::Primary,
        "backup" => WaSlot::Backup,
        _ => return Ok(Err("Pilih nomor utama atau cadangan.".to_owned())),
    };
    let before = PlatformSetting::singleton().await?.active_wa_slot;
    let after = match slot {
        WaSlot::Primary => switch_wa_to_primary(None).await?,
        WaSlot::Backup => switch_wa_to_backup(None).await?,
    };
    record(
        admin,
        None,
        "admin.wa_switch",
        "platform",
        "wa",
        Some(json!({ "from": slot_key(before), "to": slot_key(after.active_wa_slot) })),
    )
    .await?;
    Ok(Ok(after))
}

fn slot_key(slot: WaSlot) -> &'static str {
    match slot {
        WaSlot::Primary => "primary",
        WaSlot::Backup => "backup",
    }
}

/// Hourly and daily send limits for the Bebasuhan number (PRD 4.3 #5).
pub async fn update_wa_limits(admin: &User, raw_hourly: &str, raw_daily: &str) -> laravel::Result<Result<(), String>> {
    let hourly = raw_hourly.trim().parse::<i32>().ok();
    let daily = raw_daily.trim().parse::<i32>().ok();
    let (Some(h), Some(d)) = (hourly, daily) else {
        return Ok(Err(LIMITS_ERROR.to_owned()));
    };
    if !(1..=MAX_WA_HOURLY).contains(&h) || !(1..=MAX_WA_DAILY).contains(&d) || d < h {
        return Ok(Err(LIMITS_ERROR.to_owned()));
    }
    let mut settings = PlatformSetting::singleton().await?;
    let from = json!([settings.hourly_limit, settings.daily_limit]);
    update!(settings {
        hourly_limit: h,
        daily_limit: d,
        updated_at: laravel::now(),
    })
    .await?;
    record(
        admin,
        None,
        "admin.wa_limits",
        "platform",
        "wa",
        Some(json!({ "from": from, "to": [h, d] })),
    )
    .await?;
    Ok(Ok(()))
}

/// Official texts for automated notices on the Bebasuhan number; `None` puts an event back on the system text.
pub async fn save_wa_templates(admin: &User, entries: &[(OfficialWaEvent, Option<String>)]) -> laravel::Result<()> {
    db::transaction(async |_| {
        for (event, template) in entries {
            let existing = PlatformWaTemplate::query()
                .filter(PlatformWaTemplate::event.eq(event.key()))
                .first()
                .await?;
            if let Some(mut row) = existing {
                update!(row {
                    template: template.clone(),
                    updated_at: laravel::now(),
                })
                .await?;
            } else {
                create!(PlatformWaTemplate {
                    event: event.key(),
                    template: template.clone(),
                    created_at: laravel::now(),
                    updated_at: laravel::now(),
                })
                .await?;
            }
        }
        let customized: Vec<&str> = entries
            .iter()
            .filter(|(_, t)| t.is_some())
            .map(|(e, _)| e.key())
            .collect();
        record(
            admin,
            None,
            "admin.wa_templates",
            "platform",
            "wa",
            Some(json!({ "customizedEvents": customized })),
        )
        .await?;
        Ok(())
    })
    .await
}

const LIMITS_ERROR: &str =
    "Batas per jam 1 sampai 1.000, per hari 1 sampai 10.000, dan per hari minimal sama dengan per jam.";
