use std::collections::HashMap;

use laravel::db;
use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;

use crate::actions::audit;
use crate::models::{
    AfterFullMode, Customer, LoyaltyMilestone, LoyaltyMode, LoyaltyProgram, LoyaltyRewardType, LoyaltyStamp,
    LoyaltyStampReward, Order, OrderItem, PayStatus, Service, Shop, StampIcon, Voucher, VoucherRedemption, VoucherType,
};
use crate::support::format::rupiah;
use crate::support::loyalty_rules::{best_text_on, is_light_color, walk_stamps};
use crate::support::order_code::new_order_code;
use crate::support::order_status::OrderStatus;
use crate::support::tenant::ShopScope;

#[derive(Clone, Debug, Serialize)]
pub struct MilestoneView {
    pub stamp_number: i32,
    pub badge_text: String,
    pub reward_type: LoyaltyRewardType,
    pub reward_value: i32,
    pub reward_service_id: Option<u64>,
    pub reward_label: String,
    pub summary: String,
}

pub fn milestone_summary(reward_type: LoyaltyRewardType, value: i32, label: &str) -> String {
    if !label.trim().is_empty() {
        return label.trim().to_owned();
    }
    match reward_type {
        LoyaltyRewardType::Persen => format!("Diskon {value}%"),
        LoyaltyRewardType::Nominal => format!("Potongan {}", rupiah(i64::from(value))),
        LoyaltyRewardType::GratisLayanan => "Gratis layanan".to_owned(),
    }
}

pub fn milestone_view(m: &LoyaltyMilestone) -> MilestoneView {
    MilestoneView {
        stamp_number: m.stamp_number,
        badge_text: m.badge_text.clone(),
        reward_type: m.reward_type,
        reward_value: m.reward_value,
        reward_service_id: m.reward_service_id,
        reward_label: m.reward_label.clone(),
        summary: milestone_summary(m.reward_type, m.reward_value, &m.reward_label),
    }
}

/// Older single-reward programs had no milestone rows: show their one reward on the last slot.
fn legacy_milestone(p: &LoyaltyProgram) -> Vec<MilestoneView> {
    if p.reward_value < 1 || p.target_stamps < 1 {
        return Vec::new();
    }
    let label = if p.reward_label.trim().is_empty() {
        "Hadiah kartu stempel".to_owned()
    } else {
        p.reward_label.trim().to_owned()
    };
    vec![MilestoneView {
        stamp_number: p.target_stamps,
        badge_text: if p.reward_type == LoyaltyRewardType::Persen {
            format!("{}%", p.reward_value)
        } else {
            "HADIAH".to_owned()
        },
        reward_type: p.reward_type,
        reward_value: p.reward_value,
        reward_service_id: None,
        summary: milestone_summary(p.reward_type, p.reward_value, &label),
        reward_label: label,
    }]
}

pub async fn load_milestones(shop_id: u64, program: &LoyaltyProgram) -> laravel::Result<Vec<MilestoneView>> {
    let rows = LoyaltyMilestone::query()
        .filter(LoyaltyMilestone::shop_id.eq(shop_id))
        .order_by(LoyaltyMilestone::stamp_number.asc())
        .get()
        .await?;
    Ok(if rows.is_empty() {
        legacy_milestone(program)
    } else {
        rows.iter().map(milestone_view).collect()
    })
}

async fn balance(shop_id: u64, customer_id: u64) -> laravel::Result<i32> {
    let rows = LoyaltyStamp::query()
        .filter(LoyaltyStamp::shop_id.eq(shop_id) & LoyaltyStamp::customer_id.eq(customer_id))
        .get()
        .await?;
    Ok(rows.iter().map(|s| s.stamps_delta).sum())
}

/// Balances for the customer list.
pub async fn stamp_balances(shop_id: u64) -> laravel::Result<HashMap<u64, i32>> {
    let mut out: HashMap<u64, i32> = HashMap::new();
    for s in LoyaltyStamp::query()
        .filter(LoyaltyStamp::shop_id.eq(shop_id))
        .get()
        .await?
    {
        *out.entry(s.customer_id).or_default() += s.stamps_delta;
    }
    for v in out.values_mut() {
        *v = (*v).max(0);
    }
    Ok(out)
}

/// Gives stamps once an order is both selesai and lunas (PRD E5), whichever happens last.
/// Call inside the transaction that made the change. Idempotent: one stamp row per order.
/// Never sends any WA message: reward vouchers show on the track link only.
pub async fn award_stamps_for_order(shop_id: u64, order_id: u64) -> laravel::Result<Option<Vec<u64>>> {
    let Some(order) = Order::query()
        .filter(Order::shop_id.eq(shop_id) & Order::id.eq(order_id))
        .first()
        .await?
    else {
        return Ok(None);
    };
    if order.status != OrderStatus::Selesai || order.pay_status != PayStatus::Lunas || order.parent_order_id.is_some() {
        return Ok(None);
    }
    let Some(shop) = Shop::find(shop_id).await? else {
        return Ok(None);
    };
    if !shop.is_pro() {
        return Ok(None);
    }
    let Some(program) = LoyaltyProgram::first_where(LoyaltyProgram::shop_id.eq(shop_id)).await? else {
        return Ok(None);
    };
    if !program.active || program.target_stamps < 1 {
        return Ok(None);
    }

    // Serialize per customer so two orders finishing together cannot race on the same card.
    let Some(customer) = Customer::query()
        .filter(Customer::shop_id.eq(shop_id) & Customer::id.eq(order.customer_id))
        .lock_for_update()
        .first()
        .await?
    else {
        return Ok(None);
    };
    if customer.anonymized_at.is_some() {
        return Ok(None);
    }
    if LoyaltyStamp::query()
        .filter(LoyaltyStamp::order_id.eq(order.id))
        .exists()
        .await?
    {
        return Ok(None);
    }

    let earned = match program.mode {
        LoyaltyMode::PerOrder => 1,
        LoyaltyMode::PerPasang => {
            OrderItem::query()
                .filter(OrderItem::shop_id.eq(shop_id) & OrderItem::order_id.eq(order.id))
                .count()
                .await? as i32
        }
    };
    if earned < 1 {
        return Ok(None);
    }

    let current = balance(shop_id, customer.id).await?;
    let milestones = load_milestones(shop_id, &program).await?;
    let slots: Vec<i32> = milestones.iter().map(|m| m.stamp_number).collect();
    let walk = walk_stamps(current, earned, program.target_stamps, program.after_full_mode, &slots);

    let stamp = create!(LoyaltyStamp {
        shop: &shop,
        customer_id: customer.id,
        order_id: Some(order.id),
        stamps_delta: walk.delta,
        created_at: laravel::now(),
    })
    .await?;

    let prices: HashMap<u64, i32> = Service::query()
        .filter(Service::shop_id.eq(shop_id))
        .get()
        .await?
        .into_iter()
        .map(|s| (s.id, s.price))
        .collect();
    let expires_at: Timestamp = laravel::now()
        .checked_add(i64::from(program.valid_days).days())
        .map(Into::into)
        .unwrap_or_else(|_| laravel::now().into());

    let mut voucher_ids = Vec::new();
    for slot in &walk.hit_slots {
        let Some(m) = milestones.iter().find(|m| m.stamp_number == *slot) else {
            continue;
        };
        let kind = if m.reward_type == LoyaltyRewardType::Persen {
            VoucherType::Persen
        } else {
            VoucherType::Nominal
        };
        let value = match (m.reward_type, m.reward_service_id) {
            (LoyaltyRewardType::GratisLayanan, Some(sid)) => prices.get(&sid).copied().unwrap_or(m.reward_value),
            _ => m.reward_value,
        };
        if value < 1 {
            continue;
        }
        let label: String = if m.badge_text.is_empty() {
            m.reward_label.clone()
        } else {
            format!("{} · {}", m.badge_text, m.reward_label)
        }
        .chars()
        .take(80)
        .collect();

        let mut voucher = None;
        for attempt in 0..5 {
            let code = new_order_code("BSH").replacen("BSH", "HADIAH", 1);
            match create!(Voucher {
                shop: &shop,
                code,
                kind,
                value,
                min_spend: 0,
                max_uses: Some(1),
                max_uses_per_customer: 1,
                expires_at: Some(expires_at),
                customer_id: Some(customer.id),
                label: Some(label.clone()),
                active: true,
            })
            .await
            {
                Ok(v) => {
                    voucher = Some(v);
                    break;
                }
                Err(err) if db::is_unique_violation(&err) && attempt < 4 => continue,
                Err(err) => return Err(err),
            }
        }
        let Some(voucher) = voucher else { continue };
        create!(LoyaltyStampReward {
            shop: &shop,
            stamp_id: stamp.id,
            stamp_number: *slot,
            voucher_id: voucher.id,
            created_at: laravel::now(),
        })
        .await?;
        voucher_ids.push(voucher.id);
    }

    if let Some(first) = voucher_ids.first() {
        let mut stamp = stamp;
        update!(stamp {
            reward_voucher_id: Some(*first),
        })
        .await?;
    }
    Ok(Some(voucher_ids))
}

/// Manual reset ("stop" mode or on request): writes a negative row so the history stays.
pub async fn reset_customer_card(scope: &ShopScope, customer_id: u64) -> laravel::Result<Result<i32, &'static str>> {
    if !scope.shop.is_pro() {
        return Err(laravel::abort(403));
    }
    db::transaction(async |_| {
        let Some(customer) = Customer::for_shop(scope)
            .filter(Customer::id.eq(customer_id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(Err("Pelanggan tidak ditemukan."));
        };
        let current = balance(scope.shop_id, customer.id).await?;
        if current <= 0 {
            return Ok(Err("Stempel pelanggan sudah 0."));
        }
        create!(LoyaltyStamp {
            shop: &scope.shop,
            customer_id: customer.id,
            order_id: None::<u64>,
            stamps_delta: -current,
            created_at: laravel::now(),
        })
        .await?;
        audit::record(
            scope,
            "loyalty.reset",
            "customer",
            customer.id,
            Some(serde_json::json!({ "customerName": customer.name, "previousStamps": current })),
        )
        .await?;
        Ok(Ok(current))
    })
    .await
}

#[derive(Clone, Debug, Serialize)]
pub struct SlotView {
    pub number: i32,
    pub filled: bool,
    pub milestone: Option<MilestoneView>,
}

#[derive(Clone, Debug, Serialize)]
pub struct RewardView {
    pub code: String,
    pub label: Option<String>,
    pub value_label: String,
    pub expires_label: Option<String>,
}

/// Everything the shared `components.stamp_card` macro draws.
#[derive(Clone, Debug, Serialize)]
pub struct StampCardView {
    pub title: String,
    pub bg: String,
    pub accent: String,
    pub fg: &'static str,
    pub accent_fg: &'static str,
    pub muted_fg: &'static str,
    pub surface_bg: &'static str,
    pub hairline: &'static str,
    pub border: &'static str,
    pub columns: i32,
    pub icon: StampIcon,
    pub note: Option<String>,
    pub stamps: i32,
    pub target: i32,
    pub rule_text: String,
    pub milestones: Vec<MilestoneView>,
    pub slots: Vec<SlotView>,
    pub rewards: Vec<RewardView>,
    pub full_stop: bool,
}

/// The card's look and rules, from a saved program or from the settings form (live preview).
#[derive(Clone, Debug)]
pub struct CardDesign {
    pub mode: LoyaltyMode,
    pub target_stamps: i32,
    pub after_full_mode: AfterFullMode,
    pub card_title: String,
    pub card_bg_color: String,
    pub card_accent_color: String,
    pub card_columns: i32,
    pub stamp_icon: StampIcon,
    pub card_note: Option<String>,
}

impl CardDesign {
    pub fn of(p: &LoyaltyProgram) -> Self {
        Self {
            mode: p.mode,
            target_stamps: p.target_stamps,
            after_full_mode: p.after_full_mode,
            card_title: p.card_title.clone(),
            card_bg_color: p.card_bg_color.clone(),
            card_accent_color: p.card_accent_color.clone(),
            card_columns: p.card_columns,
            stamp_icon: p.stamp_icon,
            card_note: p.card_note.clone(),
        }
    }
}

pub fn build_card(program: &CardDesign, milestones: Vec<MilestoneView>, stamps: i32, live: bool) -> StampCardView {
    let target = program.target_stamps.clamp(2, 30);
    let stamps = stamps.clamp(0, target);
    let bg = program.card_bg_color.clone();
    let accent = program.card_accent_color.clone();
    let fg = best_text_on(&bg);
    let light = is_light_color(&bg);
    let mode = match program.mode {
        LoyaltyMode::PerPasang => "1 stempel per pasang",
        LoyaltyMode::PerOrder => "1 stempel per order",
    };
    let after = match program.after_full_mode {
        AfterFullMode::AutoResetCarry => " Penuh → lanjut kartu baru.",
        AfterFullMode::AutoReset => " Penuh → mulai ulang dari 0.",
        AfterFullMode::Stop => " Kartu berlaku 1 siklus penuh.",
    };
    let slots = (1..=target)
        .map(|n| SlotView {
            number: n,
            filled: n <= stamps,
            milestone: milestones.iter().find(|m| m.stamp_number == n).cloned(),
        })
        .collect();
    StampCardView {
        title: if program.card_title.is_empty() {
            "Kartu Stempel".to_owned()
        } else {
            program.card_title.clone()
        },
        accent_fg: best_text_on(&accent),
        muted_fg: if fg == "#ffffff" {
            "rgba(255,255,255,0.82)"
        } else {
            "rgba(20,20,20,0.72)"
        },
        surface_bg: if light {
            "rgba(20,20,20,0.06)"
        } else {
            "rgba(255,255,255,0.14)"
        },
        hairline: if light {
            "rgba(20,20,20,0.14)"
        } else {
            "rgba(255,255,255,0.18)"
        },
        border: if light {
            "rgba(20,20,20,0.14)"
        } else {
            "rgba(20,20,20,0.22)"
        },
        bg,
        accent,
        fg,
        columns: program.card_columns.clamp(3, 6),
        icon: program.stamp_icon,
        note: program.card_note.clone(),
        stamps,
        target,
        rule_text: format!("{mode} yang selesai dan lunas.{after}"),
        milestones,
        slots,
        rewards: Vec::new(),
        full_stop: live && program.after_full_mode == AfterFullMode::Stop && stamps >= target,
    }
}

async fn active_program(shop: &Shop) -> laravel::Result<Option<LoyaltyProgram>> {
    if !shop.is_pro() {
        return Ok(None);
    }
    LoyaltyProgram::first_where(LoyaltyProgram::shop_id.eq(shop.id) & LoyaltyProgram::active.eq(true)).await
}

/// Storefront promo card (Pro, program on); contains zero customer PII.
pub async fn public_preview(shop: &Shop) -> laravel::Result<Option<StampCardView>> {
    let Some(program) = active_program(shop).await? else {
        return Ok(None);
    };
    let milestones = load_milestones(shop.id, &program).await?;
    Ok(Some(build_card(&CardDesign::of(&program), milestones, 0, false)))
}

/// Track-link card: real balance + unused personal reward vouchers.
pub async fn customer_card(shop: &Shop, customer_id: u64) -> laravel::Result<Option<StampCardView>> {
    let Some(program) = active_program(shop).await? else {
        return Ok(None);
    };
    let milestones = load_milestones(shop.id, &program).await?;
    let stamps = balance(shop.id, customer_id).await?.max(0);
    let mut card = build_card(&CardDesign::of(&program), milestones, stamps, true);

    let now: Timestamp = laravel::now().into();
    let vouchers = Voucher::query()
        .filter(
            Voucher::shop_id.eq(shop.id)
                & Voucher::customer_id.eq(customer_id)
                & Voucher::active.eq(true)
                & (Voucher::expires_at.is_null() | Voucher::expires_at.gt(now)),
        )
        .get()
        .await?;
    for v in vouchers {
        let used = VoucherRedemption::query()
            .with(VoucherRedemption::order)
            .filter(VoucherRedemption::voucher_id.eq(v.id))
            .get()
            .await?
            .iter()
            .any(|r| !matches!(r.order.status, OrderStatus::Batal | OrderStatus::Ditolak));
        if used {
            continue;
        }
        card.rewards.push(RewardView {
            value_label: match v.kind {
                VoucherType::Persen => format!("Diskon {}%", v.value),
                VoucherType::Nominal => format!("Potongan {}", rupiah(i64::from(v.value))),
            },
            expires_label: v
                .expires_at
                .map(|ts| crate::support::format::format_datetime_tz(ts, &shop.timezone)),
            code: v.code,
            label: v.label,
        });
    }
    Ok(Some(card))
}

pub struct StampSummary {
    pub stamps: i32,
    pub target: i32,
    pub stop_full: bool,
}

pub async fn customer_summary(shop_id: u64, customer_id: u64) -> laravel::Result<Option<StampSummary>> {
    let Some(program) = LoyaltyProgram::first_where(LoyaltyProgram::shop_id.eq(shop_id)).await? else {
        return Ok(None);
    };
    if !program.active {
        return Ok(None);
    }
    let stamps = balance(shop_id, customer_id).await?.max(0);
    Ok(Some(StampSummary {
        stamps,
        target: program.target_stamps,
        stop_full: program.after_full_mode == AfterFullMode::Stop && stamps >= program.target_stamps,
    }))
}

pub struct MilestoneInput {
    pub stamp_number: i32,
    pub badge_text: String,
    pub reward_type: LoyaltyRewardType,
    pub reward_value: i32,
    pub reward_service_id: Option<u64>,
    pub reward_label: String,
}

pub struct LoyaltyInput {
    pub active: bool,
    pub mode: LoyaltyMode,
    pub target_stamps: i32,
    pub valid_days: i32,
    pub after_full_mode: AfterFullMode,
    pub card_title: String,
    pub card_bg_color: String,
    pub card_accent_color: String,
    pub card_columns: i32,
    pub stamp_icon: StampIcon,
    pub card_note: Option<String>,
    pub milestones: Vec<MilestoneInput>,
}

pub async fn save_settings(scope: &ShopScope, mut input: LoyaltyInput) -> laravel::Result<()> {
    scope.require_owner()?;
    if !scope.shop.is_pro() {
        return Err(laravel::abort(403));
    }
    // A free-service reward is worth the service's current price; foreign service ids are dropped.
    let prices: HashMap<u64, i32> = Service::query()
        .filter(Service::shop_id.eq(scope.shop_id))
        .get()
        .await?
        .into_iter()
        .map(|s| (s.id, s.price))
        .collect();
    input.milestones.sort_by_key(|m| m.stamp_number);
    for m in &mut input.milestones {
        let valid = m.reward_service_id.filter(|id| prices.contains_key(id));
        if m.reward_type == LoyaltyRewardType::GratisLayanan {
            if let Some(id) = valid {
                m.reward_value = prices[&id];
            }
            m.reward_service_id = valid;
        } else {
            m.reward_service_id = None;
        }
    }
    let last = input.milestones.last();
    let legacy_type = if last.is_some_and(|m| m.reward_type == LoyaltyRewardType::Persen) {
        LoyaltyRewardType::Persen
    } else {
        LoyaltyRewardType::Nominal
    };
    let legacy_value = last.map_or(0, |m| m.reward_value);
    let legacy_label = last.map_or(String::new(), |m| m.reward_label.clone());

    db::transaction(async |_| {
        let existing = LoyaltyProgram::first_where(LoyaltyProgram::shop_id.eq(scope.shop_id)).await?;
        match existing {
            Some(mut p) => {
                update!(p {
                    active: input.active,
                    mode: input.mode,
                    target_stamps: input.target_stamps,
                    after_full_mode: input.after_full_mode,
                    card_title: input.card_title.clone(),
                    card_bg_color: input.card_bg_color.clone(),
                    card_accent_color: input.card_accent_color.clone(),
                    card_columns: input.card_columns,
                    stamp_icon: input.stamp_icon,
                    card_note: input.card_note.clone(),
                    valid_days: input.valid_days,
                    reward_type: legacy_type,
                    reward_value: legacy_value,
                    reward_label: legacy_label.clone(),
                })
                .await?;
            }
            None => {
                create!(LoyaltyProgram {
                    shop: &scope.shop,
                    active: input.active,
                    mode: input.mode,
                    target_stamps: input.target_stamps,
                    after_full_mode: input.after_full_mode,
                    card_title: input.card_title.clone(),
                    card_bg_color: input.card_bg_color.clone(),
                    card_accent_color: input.card_accent_color.clone(),
                    card_columns: input.card_columns,
                    stamp_icon: input.stamp_icon,
                    card_note: input.card_note.clone(),
                    valid_days: input.valid_days,
                    reward_type: legacy_type,
                    reward_value: legacy_value,
                    reward_label: legacy_label.clone(),
                })
                .await?;
            }
        }
        LoyaltyMilestone::query()
            .filter(LoyaltyMilestone::shop_id.eq(scope.shop_id))
            .delete()
            .await?;
        for m in &input.milestones {
            create!(LoyaltyMilestone {
                shop: &scope.shop,
                stamp_number: m.stamp_number,
                badge_text: m.badge_text.clone(),
                reward_type: m.reward_type,
                reward_value: m.reward_value,
                reward_service_id: m.reward_service_id,
                reward_label: m.reward_label.clone(),
            })
            .await?;
        }
        audit::record(
            scope,
            "loyalty.update",
            "loyalty",
            scope.shop_id,
            Some(serde_json::json!({
                "active": input.active,
                "targetStamps": input.target_stamps,
                "afterFullMode": input.after_full_mode,
                "milestones": input.milestones.len(),
            })),
        )
        .await?;
        Ok(())
    })
    .await
}
