use std::collections::HashMap;

use laravel::db::{self, values};
use laravel::model::{create, update};
use laravel::time::Timestamp;

use crate::actions::{audit, customers};
use crate::models::{Campaign, CampaignKind, CampaignQueueEntry, Customer, Order, Plan, QueueStatus, Shop, Voucher};
use crate::support::campaign_rules::{auto_default, due_for_wash_reminder, is_birthday, render_campaign_message};
use crate::support::format::local_date;
use crate::support::format::today_in;
use crate::support::segments::Segment;
use crate::support::tenant::ShopScope;
use crate::support::wa_templates::shop_catalog_url;

/// Nobody who opted out of promos, was erased (UU PDP) or has no real WA number is ever queued.
pub fn can_receive_promo(c: &customers::CustomerRow) -> bool {
    let digits = c.phone.strip_prefix("62").unwrap_or("");
    !c.anonymized
        && !c.promo_opt_out
        && c.phone.starts_with("62")
        && (8..=13).contains(&digits.len())
        && digits.bytes().all(|b| b.is_ascii_digit())
}

pub struct Recipient {
    pub id: u64,
    pub name: String,
    pub dedupe_key: String,
}

/// Inserts queue rows; an existing (campaign, customer, dedupe_key) is skipped, so re-running never doubles.
pub async fn enqueue_recipients(shop: &Shop, campaign: &Campaign, recipients: &[Recipient]) -> laravel::Result<u64> {
    if recipients.is_empty() {
        return Ok(0);
    }
    let voucher_code = match campaign.voucher_id {
        Some(vid) => {
            Voucher::query()
                .filter(Voucher::shop_id.eq(shop.id) & Voucher::id.eq(vid))
                .value(Voucher::code)
                .await?
        }
        None => None,
    };
    let shop_url = shop_catalog_url(&shop.slug);
    let now: Timestamp = laravel::now().into();
    let rows: Vec<_> = recipients
        .iter()
        .map(|r| {
            values! {
                shop_id: shop.id,
                campaign_id: campaign.id,
                customer_id: r.id,
                dedupe_key: r.dedupe_key.clone(),
                message: render_campaign_message(&campaign.message_template, &r.name, voucher_code.as_deref(), &shop_url),
                status: "menunggu",
                created_at: now,
            }
        })
        .collect();
    db::table("campaign_queue").insert_or_ignore(rows).await
}

/// A campaign may only carry a general voucher of this shop (personal reward vouchers are not shareable).
async fn general_voucher_exists(shop_id: u64, voucher_id: u64) -> laravel::Result<bool> {
    Voucher::query()
        .filter(Voucher::shop_id.eq(shop_id) & Voucher::id.eq(voucher_id) & Voucher::customer_id.is_null())
        .exists()
        .await
}

pub struct ManualCampaignInput {
    pub name: String,
    pub segment: Option<Segment>,
    pub tag: Option<String>,
    pub template: String,
    pub voucher_id: Option<u64>,
}

/// Owner builds a manual campaign; recipients are picked on the server from segment/tag (PRD E3).
pub async fn create_manual(
    scope: &ShopScope,
    input: ManualCampaignInput,
) -> laravel::Result<Result<(u64, u64), &'static str>> {
    scope.require_owner()?;
    if !scope.shop.is_pro() {
        return Err(laravel::abort(403));
    }
    if let Some(vid) = input.voucher_id
        && !general_voucher_exists(scope.shop_id, vid).await?
    {
        return Ok(Err("Voucher tidak ditemukan."));
    }
    let recipients: Vec<Recipient> = customers::customer_stats_for_shop(scope.shop_id)
        .await?
        .into_iter()
        .filter(|c| {
            can_receive_promo(c)
                && input.segment.is_none_or(|s| c.segments.contains(&s))
                && input.tag.as_ref().is_none_or(|t| c.tags.contains(t))
        })
        .map(|c| Recipient {
            id: c.id,
            name: c.name,
            dedupe_key: String::new(),
        })
        .collect();

    db::transaction(async |_| {
        let campaign = create!(Campaign {
            shop: &scope.shop,
            name: input.name.clone(),
            kind: CampaignKind::Manual,
            target_segment: input.segment.map(|s| s.key().to_owned()),
            target_tag: input.tag.clone(),
            message_template: input.template.clone(),
            voucher_id: input.voucher_id,
            active: true,
            created_at: laravel::now(),
        })
        .await?;
        let queued = enqueue_recipients(&scope.shop, &campaign, &recipients).await?;
        audit::record(
            scope,
            "campaign.create",
            "campaign",
            campaign.id,
            Some(serde_json::json!({ "name": campaign.name, "queued": queued })),
        )
        .await?;
        Ok(Ok((campaign.id, queued)))
    })
    .await
}

pub struct CampaignRow {
    pub campaign: Campaign,
    pub waiting: usize,
    pub sent: usize,
    pub skipped: usize,
}

/// Campaigns with queue counts. Staff may see them: they are the ones pressing Kirim (PRD E3).
pub async fn list(scope: &ShopScope) -> laravel::Result<Vec<CampaignRow>> {
    let campaigns = Campaign::for_shop(scope)
        .order_by(Campaign::created_at.desc())
        .order_by(Campaign::id.desc())
        .get()
        .await?;
    let entries = CampaignQueueEntry::for_shop(scope).get().await?;
    Ok(campaigns
        .into_iter()
        .map(|c| {
            let count = |s: QueueStatus| {
                entries
                    .iter()
                    .filter(|e| e.campaign_id == c.id && e.status == s)
                    .count()
            };
            CampaignRow {
                waiting: count(QueueStatus::Menunggu),
                sent: count(QueueStatus::Terkirim),
                skipped: count(QueueStatus::Dilewati),
                campaign: c,
            }
        })
        .collect())
}

pub struct QueueItem {
    pub id: u64,
    pub name: String,
    pub phone: String,
    pub message: String,
}

/// Waiting queue entries for one campaign, re-checking opt-out and erasure at read time.
pub async fn waiting_queue(scope: &ShopScope, campaign_id: u64) -> laravel::Result<Vec<QueueItem>> {
    let entries = CampaignQueueEntry::for_shop(scope)
        .with(CampaignQueueEntry::customer)
        .filter(CampaignQueueEntry::campaign_id.eq(campaign_id) & CampaignQueueEntry::status.eq(QueueStatus::Menunggu))
        .order_by(CampaignQueueEntry::created_at.asc())
        .order_by(CampaignQueueEntry::id.asc())
        .limit(200)
        .get()
        .await?;
    Ok(entries
        .into_iter()
        .filter(|e| !e.customer.promo_opt_out && e.customer.anonymized_at.is_none())
        .map(|e| QueueItem {
            id: e.id,
            name: e.customer.name.clone(),
            phone: e.customer.phone.clone(),
            message: e.message,
        })
        .collect())
}

pub async fn find_waiting(scope: &ShopScope, id: u64) -> laravel::Result<CampaignQueueEntry> {
    CampaignQueueEntry::for_shop(scope)
        .with(CampaignQueueEntry::customer)
        .filter(CampaignQueueEntry::id.eq(id))
        .first_or_fail()
        .await
}

/// Staff tapped "Kirim via WA" or "Lewati"; only waiting entries change.
pub async fn set_queue_status(scope: &ShopScope, id: u64, status: QueueStatus) -> laravel::Result<bool> {
    let mut entry = find_waiting(scope, id).await?;
    if entry.status != QueueStatus::Menunggu {
        return Ok(false);
    }
    if status == QueueStatus::Terkirim {
        let now: Timestamp = laravel::now().into();
        update!(entry {
            status,
            sent_at: Some(now),
            sent_by: Some(scope.user_id),
        })
        .await?;
    } else {
        update!(entry { status }).await?;
    }
    Ok(true)
}

/// "Jangan dikirimi promo": flag the customer and drop every waiting entry of theirs.
pub async fn opt_out_from_queue(scope: &ShopScope, id: u64) -> laravel::Result<()> {
    let entry = find_waiting(scope, id).await?;
    db::transaction(async |_| {
        Customer::for_shop(scope)
            .filter(Customer::id.eq(entry.customer_id))
            .update()
            .promo_opt_out(true)
            .await?;
        CampaignQueueEntry::for_shop(scope)
            .filter(
                CampaignQueueEntry::customer_id.eq(entry.customer_id)
                    & CampaignQueueEntry::status.eq(QueueStatus::Menunggu),
            )
            .update()
            .status(QueueStatus::Dilewati)
            .await?;
        Ok(())
    })
    .await
}

pub async fn general_vouchers(scope: &ShopScope) -> laravel::Result<Vec<Voucher>> {
    Voucher::for_shop(scope)
        .filter(Voucher::active.eq(true) & Voucher::customer_id.is_null())
        .order_by(Voucher::code.asc())
        .get()
        .await
}

pub struct AutoSetting {
    pub kind: CampaignKind,
    pub active: bool,
    pub trigger_days: Option<i32>,
    pub template: String,
    pub voucher_id: Option<u64>,
}

/// Settings for the three automatic campaigns, filled with defaults when not saved yet.
pub async fn auto_settings(scope: &ShopScope) -> laravel::Result<Vec<AutoSetting>> {
    scope.require_owner()?;
    let rows = Campaign::for_shop(scope)
        .filter(Campaign::kind.is_in(CampaignKind::AUTO))
        .get()
        .await?;
    Ok(CampaignKind::AUTO
        .into_iter()
        .map(|kind| match rows.iter().find(|r| r.kind == kind) {
            Some(r) => AutoSetting {
                kind,
                active: r.active,
                trigger_days: r.trigger_days,
                template: r.message_template.clone(),
                voucher_id: r.voucher_id,
            },
            None => {
                let d = auto_default(kind);
                AutoSetting {
                    kind,
                    active: false,
                    trigger_days: d.trigger_days,
                    template: d.template.to_owned(),
                    voucher_id: None,
                }
            }
        })
        .collect())
}

/// One campaign row per automatic kind per shop; saving updates it in place.
pub async fn save_auto(scope: &ShopScope, setting: AutoSetting) -> laravel::Result<bool> {
    scope.require_owner()?;
    if !scope.shop.is_pro() {
        return Err(laravel::abort(403));
    }
    if let Some(vid) = setting.voucher_id
        && !general_voucher_exists(scope.shop_id, vid).await?
    {
        return Ok(false);
    }
    let trigger_days = if setting.kind == CampaignKind::CuciUlang {
        setting.trigger_days
    } else {
        None
    };
    db::transaction(async |_| {
        let existing = Campaign::for_shop(scope)
            .filter(Campaign::kind.eq(setting.kind))
            .lock_for_update()
            .first()
            .await?;
        let id = match existing {
            Some(mut c) => {
                update!(c {
                    active: setting.active,
                    trigger_days,
                    message_template: setting.template.clone(),
                    voucher_id: setting.voucher_id,
                })
                .await?;
                c.id
            }
            None => {
                create!(Campaign {
                    shop: &scope.shop,
                    name: auto_default(setting.kind).name,
                    kind: setting.kind,
                    message_template: setting.template.clone(),
                    voucher_id: setting.voucher_id,
                    trigger_days,
                    active: setting.active,
                    created_at: laravel::now(),
                })
                .await?
                .id
            }
        };
        audit::record(
            scope,
            "campaign.auto_update",
            "campaign",
            id,
            Some(serde_json::json!({ "kind": setting.kind.key(), "active": setting.active })),
        )
        .await?;
        Ok(true)
    })
    .await
}

/// Daily job (PRD E3): builds wa.me queue entries for active automatic campaigns of Pro shops.
/// Never sends anything itself. Idempotent through campaign_queue's unique (campaign, customer, dedupe_key).
pub async fn run_auto_campaigns() -> laravel::Result<u64> {
    let active = Campaign::query()
        .filter(Campaign::active.eq(true) & Campaign::kind.is_in(CampaignKind::AUTO))
        .get()
        .await?;
    let mut by_shop: HashMap<u64, Vec<Campaign>> = HashMap::new();
    for c in active {
        by_shop.entry(c.shop_id).or_default().push(c);
    }

    let mut queued = 0;
    for (shop_id, list) in by_shop {
        let Some(shop) = Shop::find(shop_id).await? else {
            continue;
        };
        if shop.plan != Plan::Pro || shop.is_suspended() {
            continue;
        }
        let today = today_in(&shop.timezone);
        let stats = customers::customer_stats_for_shop(shop_id).await?;
        let eligible: Vec<&customers::CustomerRow> = stats.iter().filter(|c| can_receive_promo(c)).collect();

        // Latest countable order per customer, anchored on the day it was finished (or created if not finished yet).
        let mut orders = Order::query().filter(Order::shop_id.eq(shop_id)).get().await?;
        orders.retain(customers::is_countable);
        orders.sort_by(|a, b| a.created_at.cmp(&b.created_at).then(a.id.cmp(&b.id)));
        let last: HashMap<u64, &Order> = orders.iter().map(|o| (o.customer_id, o)).collect();

        for campaign in &list {
            let recipients: Vec<Recipient> = match campaign.kind {
                CampaignKind::CuciUlang => match campaign.trigger_days {
                    Some(days) => eligible
                        .iter()
                        .filter_map(|c| {
                            let o = last.get(&c.id)?;
                            let anchor = local_date(o.completed_at.unwrap_or(o.created_at), &shop.timezone);
                            due_for_wash_reminder(anchor, today, days).then(|| Recipient {
                                id: c.id,
                                name: c.name.clone(),
                                dedupe_key: format!("o{}", o.id),
                            })
                        })
                        .collect(),
                    None => Vec::new(),
                },
                CampaignKind::AjakanBalik => eligible
                    .iter()
                    .filter_map(|c| {
                        let o = last.get(&c.id)?;
                        c.segments.contains(&Segment::Tidur).then(|| Recipient {
                            id: c.id,
                            name: c.name.clone(),
                            dedupe_key: format!("o{}", o.id),
                        })
                    })
                    .collect(),
                CampaignKind::UlangTahun => eligible
                    .iter()
                    .filter(|c| c.birth_date.is_some_and(|b| is_birthday(b, today)))
                    .map(|c| Recipient {
                        id: c.id,
                        name: c.name.clone(),
                        dedupe_key: format!("y{}", today.year()),
                    })
                    .collect(),
                CampaignKind::Manual => Vec::new(),
            };
            queued += enqueue_recipients(&shop, campaign, &recipients).await?;
        }
    }
    Ok(queued)
}
