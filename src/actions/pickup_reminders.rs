use laravel::db;
use laravel::model::update;
use laravel::time::Timestamp;

use crate::actions::wa::{self, EnqueueWaInput};
use crate::actions::wa_optins;
use crate::models::{Order, PayStatus, PlatformSetting, PlatformWaTemplate, Shop, WaMessageKind};
use crate::support::format::rupiah;
use crate::support::order_rules::order_total;
use crate::support::order_status::OrderStatus;
use crate::support::privacy::first_name;
use crate::support::wa_templates::{
    OfficialWaEvent, STOP_FOOTER, fill_template, full_name, pay_status_label, shop_track_url, time_greeting_period,
};

pub const MAX_PICKUP_REMINDERS: i32 = 2;
const DAY_SECS: i64 = 24 * 60 * 60;

pub fn elapsed_ready_days(ready_at: Timestamp, now: Timestamp) -> i32 {
    let diff = now.as_second() - ready_at.as_second();
    if diff <= 0 { 0 } else { (diff / DAY_SECS) as i32 }
}

/// Fee runs from day `start_days` inclusive: day 3 with start 3 charges one day.
pub fn storage_fee(elapsed_days: i32, start_days: Option<i32>, fee_per_day: i32) -> i32 {
    match start_days {
        Some(start) if start > 0 && fee_per_day > 0 && elapsed_days >= start => {
            (elapsed_days - start + 1) * fee_per_day
        }
        _ => 0,
    }
}

pub fn should_send_reminder(elapsed_days: i32, reminder_days: Option<i32>, sent: i32) -> bool {
    match reminder_days {
        Some(days) if days > 0 && sent < MAX_PICKUP_REMINDERS => elapsed_days >= days * (sent + 1),
        _ => false,
    }
}

pub struct ReminderMessage<'a> {
    pub shop_name: &'a str,
    pub shop_slug: &'a str,
    pub customer_name: &'a str,
    pub order_code: &'a str,
    pub track_token: &'a str,
    pub elapsed_days: i32,
    pub reminder_no: i32,
    pub storage_fee: i32,
    pub total: i32,
    pub pay_status: PayStatus,
    pub timezone: &'a str,
}

/// C2 pickup reminder: the super-admin template when set, otherwise the system text; always ends with the STOP footer.
pub fn build_reminder_message(m: &ReminderMessage<'_>, custom: Option<&str>) -> String {
    let track_url = shop_track_url(m.shop_slug, m.track_token);
    if let Some(template) = custom {
        let vars = [
            ("{nama_lengkap}", full_name(m.customer_name)),
            ("{nama}", first_name(m.customer_name)),
            ("{salam_waktu}", time_greeting_period(m.timezone).to_owned()),
            ("{toko}", m.shop_name.to_owned()),
            ("{kode}", m.order_code.to_owned()),
            ("{hari_siap}", m.elapsed_days.to_string()),
            ("{pengingat_ke}", m.reminder_no.to_string()),
            ("{biaya_simpan}", rupiah(i64::from(m.storage_fee))),
            ("{total}", rupiah(i64::from(m.total))),
            ("{status_bayar}", pay_status_label(m.pay_status).to_owned()),
            ("{link_lacak}", track_url),
        ];
        return format!("{}\n{STOP_FOOTER}", fill_template(template, &vars));
    }

    let mut lines = vec![
        format!(
            "Halo {}, pengingat ambil ke-{} dari {}.",
            first_name(m.customer_name),
            m.reminder_no,
            m.shop_name
        ),
        format!(
            "Sepatu untuk order {} sudah siap diambil selama {} hari.",
            m.order_code, m.elapsed_days
        ),
    ];
    if m.storage_fee > 0 {
        lines.push(format!(
            "Biaya simpan berjalan: {} (total tagihan {}).",
            rupiah(i64::from(m.storage_fee)),
            rupiah(i64::from(m.total))
        ));
    } else if m.pay_status != PayStatus::Lunas {
        lines.push(format!("Total tagihan: {}.", rupiah(i64::from(m.total))));
    }
    lines.push(format!("Cek detail & jam buka: {track_url}"));
    lines.push(STOP_FOOTER.to_owned());
    lines.join("\n")
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct ReminderRunSummary {
    pub checked: usize,
    pub reminders_sent: usize,
    pub storage_fees_updated: usize,
}

/// PRD D7: Pro orders sitting in `siap_diambil` get at most 2 opt-in WA reminders and a monotonic daily storage fee.
pub async fn process_pickup_reminders() -> laravel::Result<ReminderRunSummary> {
    let pro_shops = Shop::query()
        .get()
        .await?
        .into_iter()
        .filter(|s| s.is_pro() && !s.is_suspended());
    let mut summary = ReminderRunSummary::default();
    let min_optin = PlatformSetting::min_optin_timestamp().await?;
    let custom = PlatformWaTemplate::template_for(OfficialWaEvent::PickupReminder.key()).await?;

    for shop in pro_shops {
        let candidates = Order::query()
            .filter(
                Order::shop_id.eq(shop.id) & Order::status.eq(OrderStatus::SiapDiambil) & Order::ready_at.is_not_null(),
            )
            .get()
            .await?;
        for candidate in candidates {
            summary.checked += 1;
            let shop = &shop;
            let custom = &custom;
            let (fee_changed, sent) = db::transaction(async |_| {
                let Some(mut order) = Order::query()
                    .with(Order::customer)
                    .filter(Order::id.eq(candidate.id) & Order::shop_id.eq(shop.id))
                    .lock_for_update()
                    .first()
                    .await?
                else {
                    return Ok((false, false));
                };
                let Some(ready_at) = order.ready_at.filter(|_| order.status == OrderStatus::SiapDiambil) else {
                    return Ok((false, false));
                };
                let now: Timestamp = laravel::now().into();
                let elapsed = elapsed_ready_days(ready_at, now);
                let fee = order.storage_fee.max(storage_fee(
                    elapsed,
                    shop.storage_fee_start_days,
                    shop.storage_fee_per_day,
                ));
                let total = order_total(order.subtotal, order.pickup_fee, fee, order.discount);
                let fee_changed = fee != order.storage_fee || total != order.total;
                let remind = should_send_reminder(elapsed, shop.pickup_reminder_days, order.pickup_reminders_sent);
                if !fee_changed && !remind {
                    return Ok((false, false));
                }
                // The counter moves even without opt-in, so a later opt-in never triggers a backlog of reminders.
                let reminders_sent = if remind {
                    (order.pickup_reminders_sent + 1).min(MAX_PICKUP_REMINDERS)
                } else {
                    order.pickup_reminders_sent
                };
                update!(order {
                    storage_fee: fee,
                    total,
                    pickup_reminders_sent: reminders_sent,
                })
                .await?;

                let mut sent = false;
                if remind && wa_optins::is_customer_opted_in(shop.id, &order.customer.phone, min_optin).await? {
                    let body = build_reminder_message(
                        &ReminderMessage {
                            shop_name: &shop.name,
                            shop_slug: &shop.slug,
                            customer_name: &order.customer.name,
                            order_code: &order.code,
                            track_token: &order.track_token,
                            elapsed_days: elapsed,
                            reminder_no: reminders_sent,
                            storage_fee: fee,
                            total,
                            pay_status: order.pay_status,
                            timezone: &shop.timezone,
                        },
                        custom.as_deref(),
                    );
                    wa::enqueue(EnqueueWaInput {
                        shop_id: Some(shop.id),
                        order_id: Some(order.id),
                        to_phone: order.customer.phone.clone(),
                        body,
                        kind: WaMessageKind::OrderNotice,
                    })
                    .await?;
                    sent = true;
                }
                Ok((fee_changed, sent))
            })
            .await?;
            summary.storage_fees_updated += usize::from(fee_changed);
            summary.reminders_sent += usize::from(sent);
        }
    }

    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storage_fee_math_matches_next() {
        assert_eq!(storage_fee(2, Some(3), 5_000), 0);
        assert_eq!(storage_fee(3, Some(3), 5_000), 5_000);
        assert_eq!(storage_fee(5, Some(3), 5_000), 15_000);
        assert_eq!(storage_fee(5, None, 5_000), 0);
        assert_eq!(storage_fee(5, Some(3), 0), 0);
    }

    #[test]
    fn reminders_follow_interval_and_cap() {
        assert!(!should_send_reminder(1, Some(2), 0));
        assert!(should_send_reminder(2, Some(2), 0));
        assert!(!should_send_reminder(3, Some(2), 1));
        assert!(should_send_reminder(4, Some(2), 1));
        assert!(!should_send_reminder(30, Some(2), 2));
        assert!(!should_send_reminder(30, None, 0));
    }
}
