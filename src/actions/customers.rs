use std::collections::HashMap;

use laravel::db;
use laravel::model::update;
use laravel::time::Timestamp;
use laravel::time::civil::Date;

use crate::actions::{audit, loyalty};
use crate::models::{
    CampaignQueueEntry, Customer, CustomerTag, Order, WaMessage, WaMessageStatus, WaOptin, WaOptinStatus,
};
use crate::support::order_status::OrderStatus;
use crate::support::segments::{Segment, SegmentStats, classify_segments, langganan_cutoff};
use crate::support::tenant::ShopScope;

pub const ANONYMIZED_NAME: &str = "Pelanggan dihapus";
const ERASED_TEXT: &str = "[dihapus atas permintaan pelanggan]";

/// An order counts toward customer totals unless it was cancelled/rejected or is a Rp0 warranty re-do.
pub fn is_countable(order: &Order) -> bool {
    !matches!(order.status, OrderStatus::Batal | OrderStatus::Ditolak) && order.parent_order_id.is_none()
}

#[derive(Clone, Debug)]
pub struct CustomerRow {
    pub id: u64,
    pub name: String,
    pub phone: String,
    pub anonymized: bool,
    pub promo_opt_out: bool,
    pub birth_date: Option<Date>,
    pub order_count: i64,
    pub recent_orders: i64,
    pub paid_total: i64,
    pub last_order_at: Option<Timestamp>,
    pub opt_in: Option<WaOptinStatus>,
    pub segments: Vec<Segment>,
    pub tags: Vec<String>,
    pub stamps: i32,
}

/// Every customer of a shop with totals, segments and tags. VIP is a top-10% rank, so this reads the
/// whole shop; anonymized customers get no segments. Newest activity first.
// shortcut: whole shop in memory per request; fine up to tens of thousands of customers, page it in SQL beyond that.
pub async fn customer_stats_for_shop(shop_id: u64) -> laravel::Result<Vec<CustomerRow>> {
    let now: Timestamp = laravel::now().into();
    let cutoff = langganan_cutoff(now);

    let customers = Customer::query().filter(Customer::shop_id.eq(shop_id)).get().await?;
    let orders = Order::query().filter(Order::shop_id.eq(shop_id)).get().await?;
    let tags = CustomerTag::query()
        .filter(CustomerTag::shop_id.eq(shop_id))
        .order_by(CustomerTag::tag.asc())
        .get()
        .await?;
    let optins: HashMap<String, WaOptinStatus> = WaOptin::query()
        .filter(WaOptin::shop_id.eq(shop_id))
        .get()
        .await?
        .into_iter()
        .map(|o| (o.phone, o.status))
        .collect();
    let stamps = loyalty::stamp_balances(shop_id).await?;

    let mut totals: HashMap<u64, (i64, i64, i64, Option<Timestamp>)> = HashMap::new();
    for o in orders.iter().filter(|o| is_countable(o)) {
        let t = totals.entry(o.customer_id).or_default();
        t.0 += 1;
        if o.created_at >= cutoff {
            t.1 += 1;
        }
        if o.pay_status == crate::models::PayStatus::Lunas {
            t.2 += i64::from(o.total);
        }
        if t.3.is_none_or(|last| o.created_at > last) {
            t.3 = Some(o.created_at);
        }
    }
    let mut tag_map: HashMap<u64, Vec<String>> = HashMap::new();
    for t in tags {
        tag_map.entry(t.customer_id).or_default().push(t.tag);
    }

    let stats: Vec<SegmentStats> = customers
        .iter()
        .filter(|c| c.anonymized_at.is_none())
        .map(|c| {
            let t = totals.get(&c.id).copied().unwrap_or_default();
            SegmentStats {
                id: c.id,
                order_count: t.0,
                recent_orders: t.1,
                paid_total: t.2,
                last_order_at: t.3,
            }
        })
        .collect();
    let segments = classify_segments(&stats, now);

    let mut rows: Vec<CustomerRow> = customers
        .into_iter()
        .map(|c| {
            let t = totals.get(&c.id).copied().unwrap_or_default();
            CustomerRow {
                id: c.id,
                opt_in: optins.get(&c.phone).copied(),
                segments: segments.get(&c.id).cloned().unwrap_or_default(),
                tags: tag_map.remove(&c.id).unwrap_or_default(),
                stamps: stamps.get(&c.id).copied().unwrap_or(0),
                name: c.name,
                phone: c.phone,
                anonymized: c.anonymized_at.is_some(),
                promo_opt_out: c.promo_opt_out,
                birth_date: c.birth_date,
                order_count: t.0,
                recent_orders: t.1,
                paid_total: t.2,
                last_order_at: t.3,
            }
        })
        .collect();
    rows.sort_by(|a, b| {
        b.last_order_at
            .is_some()
            .cmp(&a.last_order_at.is_some())
            .then(b.last_order_at.cmp(&a.last_order_at))
            .then(b.id.cmp(&a.id))
    });
    Ok(rows)
}

/// Search by name or WA number (08… or 628…), optional segment/tag filter, max 200 rows.
pub fn filter_customers(
    rows: Vec<CustomerRow>,
    q: &str,
    segment: Option<Segment>,
    tag: Option<&str>,
) -> Vec<CustomerRow> {
    let q = q.trim().to_lowercase();
    let digits: String = q.chars().filter(char::is_ascii_digit).collect();
    let needle = match digits.strip_prefix('0') {
        Some(rest) => format!("62{rest}"),
        None => digits,
    };
    rows.into_iter()
        .filter(|c| {
            (q.is_empty() || c.name.to_lowercase().contains(&q) || (needle.len() >= 3 && c.phone.contains(&needle)))
                && segment.is_none_or(|s| c.segments.contains(&s))
                && tag.is_none_or(|t| c.tags.iter().any(|x| x == t))
        })
        .take(200)
        .collect()
}

pub async fn shop_tags(shop_id: u64) -> laravel::Result<Vec<String>> {
    let mut tags: Vec<String> = CustomerTag::query()
        .filter(CustomerTag::shop_id.eq(shop_id))
        .get()
        .await?
        .into_iter()
        .map(|t| t.tag)
        .collect();
    tags.sort();
    tags.dedup();
    Ok(tags)
}

/// Erases a customer's personal data on request (UU PDP, PRD E1/4.5). Orders and their amounts stay
/// so revenue and order counts in reports do not change; only text that identifies the person goes.
pub async fn anonymize_customer(scope: &ShopScope, id: u64) -> laravel::Result<Result<u64, &'static str>> {
    scope.require_owner()?;
    db::transaction(async |_| {
        let Some(mut customer) = Customer::for_shop(scope)
            .filter(Customer::id.eq(id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(Err("Pelanggan tidak ditemukan."));
        };
        if customer.anonymized_at.is_some() {
            return Ok(Err("Data pelanggan ini sudah dihapus."));
        }

        let old_phone = customer.phone.clone();
        // unique per row, never a valid 628… number
        let placeholder = format!("hapus-{}", customer.id);
        let now: Timestamp = laravel::now().into();
        update!(customer {
            name: ANONYMIZED_NAME,
            phone: placeholder.clone(),
            note: None::<String>,
            birth_date: None::<Date>,
            anonymized_at: Some(now),
        })
        .await?;

        let orders = Order::query()
            .filter(Order::shop_id.eq(scope.shop_id) & Order::customer_id.eq(customer.id))
            .update()
            .pickup_address(None::<String>)
            .customer_note(None::<String>)
            .await?;

        CustomerTag::query()
            .filter(CustomerTag::shop_id.eq(scope.shop_id) & CustomerTag::customer_id.eq(customer.id))
            .delete()
            .await?;
        // campaign texts carry the first name
        CampaignQueueEntry::for_shop(scope)
            .filter(CampaignQueueEntry::customer_id.eq(customer.id))
            .delete()
            .await?;
        WaOptin::for_shop(scope)
            .filter(WaOptin::phone.eq(&old_phone))
            .delete()
            .await?;
        // Queued and sent WA rows carry the number and the name in the body.
        WaMessage::query()
            .filter(
                WaMessage::shop_id.eq(scope.shop_id)
                    & WaMessage::to_phone.eq(&old_phone)
                    & WaMessage::status.is_in([WaMessageStatus::Queued, WaMessageStatus::Sending]),
            )
            .update()
            .status(WaMessageStatus::Failed)
            .last_error(Some("pelanggan dihapus".to_owned()))
            .await?;
        WaMessage::query()
            .filter(WaMessage::shop_id.eq(scope.shop_id) & WaMessage::to_phone.eq(&old_phone))
            .update()
            .to_phone(placeholder.clone())
            .body(ERASED_TEXT)
            .await?;

        // no name or number here: the point is to forget them
        audit::record(
            scope,
            "customer.anonymize",
            "customer",
            customer.id,
            Some(serde_json::json!({ "orders": orders })),
        )
        .await?;
        Ok(Ok(orders))
    })
    .await
}

pub struct ProfileInput {
    pub note: Option<String>,
    pub birth_date: Option<Date>,
    pub promo_opt_out: bool,
    pub tags: Vec<String>,
}

/// CRM fields (Pro, PRD E2). Owners and staff may edit; tags are replaced as a set.
pub async fn update_profile(scope: &ShopScope, id: u64, input: ProfileInput) -> laravel::Result<bool> {
    if !scope.shop.is_pro() {
        return Err(laravel::abort(403));
    }
    db::transaction(async |_| {
        let Some(mut customer) = Customer::for_shop(scope)
            .filter(Customer::id.eq(id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(false);
        };
        if customer.anonymized_at.is_some() {
            return Ok(false);
        }
        update!(customer {
            note: input.note.clone(),
            birth_date: input.birth_date,
            promo_opt_out: input.promo_opt_out,
        })
        .await?;
        CustomerTag::query()
            .filter(CustomerTag::shop_id.eq(scope.shop_id) & CustomerTag::customer_id.eq(id))
            .delete()
            .await?;
        for tag in &input.tags {
            laravel::model::create!(CustomerTag {
                shop: &scope.shop,
                customer: &customer,
                tag: tag.clone(),
                created_at: laravel::now(),
            })
            .await?;
        }
        Ok(true)
    })
    .await
}
