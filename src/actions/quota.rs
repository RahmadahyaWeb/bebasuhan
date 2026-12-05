use laravel::db::{self, Condition, col, values};
use laravel::http::StatusCode;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{Branch, Order, Shop};
use crate::support::format::{local_date, shop_day_start};
use crate::support::tenant::ShopScope;

/// Free: 30 orders per branch per calendar month in the shop's timezone (PRD 2.4). Warning from the 24th.
pub const FREE_ORDER_LIMIT: i32 = 30;
pub const QUOTA_WARN_AT: i32 = 24;

#[derive(Debug, thiserror::Error)]
#[error("Batas 30 order bulan ini untuk cabang ini sudah tercapai.")]
pub struct QuotaFullError;

#[derive(Debug, Serialize)]
pub struct BranchQuota {
    pub used: i32,
    pub limit: Option<i32>,
    pub warn: bool,
    pub full: bool,
}

/// The limit applies to Free shops, except in the month their Pro ended: it starts the month after (PRD F2).
pub fn quota_applies(shop: &Shop, now: Timestamp) -> bool {
    if shop.is_pro() {
        return false;
    }
    let month_start = shop_day_start(local_date(now, &shop.timezone).first_of_month(), &shop.timezone);
    shop.pro_until.is_none_or(|until| until < month_start)
}

/// Call before the order transaction: creating the month's row inside it takes gap locks that
/// deadlock concurrent first orders of the month.
pub async fn ensure_row(shop: &Shop, branch_id: u64) -> laravel::Result<()> {
    let period = period_of(laravel::now().into(), &shop.timezone);
    let id: Option<u64> = db::table("usage_counters")
        .filter(counter(shop.id, branch_id, &period))
        .value("id")
        .await?;
    if id.is_none() {
        // A lost lock race here is harmless: `take` creates the row itself when it is missing.
        let _ = db::table("usage_counters")
            .insert_or_ignore([values! { shop_id: shop.id, branch_id: branch_id, period: period, n: 0 }])
            .await;
    }
    Ok(())
}

/// Counts one new non-warranty order inside the caller's order transaction, Pro included. The
/// conditional UPDATE is atomic, so two orders racing for the 30th slot cannot both pass (PRD 4.3 #4).
pub async fn take(shop: &Shop, branch_id: u64) -> laravel::Result<()> {
    let now: Timestamp = laravel::now().into();
    let period = period_of(now, &shop.timezone);
    let limited = quota_applies(shop, now);

    let mut slot = counter(shop.id, branch_id, &period);
    if limited {
        slot &= col("n").lt(FREE_ORDER_LIMIT);
    }
    let affected = db::table("usage_counters")
        .filter(slot)
        .update(values! { n: col("n") + 1 })
        .await?;
    if affected > 0 {
        return Ok(());
    }

    // Full, or the row is missing: count under the row lock, then check. The error rolls the whole
    // order transaction back, increment included.
    db::table("usage_counters")
        .upsert(
            values! { shop_id: shop.id, branch_id: branch_id, period: period.clone(), n: 1 },
            ["shop_id", "branch_id", "period"],
            values! { n: col("usage_counters.n") + 1 },
        )
        .await?;
    let used: Option<i32> = db::table("usage_counters")
        .filter(counter(shop.id, branch_id, &period))
        .value("n")
        .await?;
    if limited && used.unwrap_or(0) > FREE_ORDER_LIMIT {
        return Err(laravel::Error::new(StatusCode::UNPROCESSABLE_ENTITY, QuotaFullError));
    }
    Ok(())
}

/// Gives the slot back when an order becomes batal/ditolak, in the month the order was made.
pub async fn release(shop: &Shop, order: &Order) -> laravel::Result<()> {
    if order.parent_order_id.is_some() {
        return Ok(());
    }
    let period = period_of(order.created_at, &shop.timezone);
    db::table("usage_counters")
        .filter(counter(shop.id, order.branch_id, &period) & col("n").gt(0))
        .update(values! { n: col("n") - 1 })
        .await?;
    Ok(())
}

/// This month's usage for one branch, for the dashboard warning and the full-quota screens.
pub async fn branch_quota(shop: &Shop, branch_id: u64) -> laravel::Result<BranchQuota> {
    let now: Timestamp = laravel::now().into();
    let used: Option<i32> = db::table("usage_counters")
        .filter(counter(shop.id, branch_id, &period_of(now, &shop.timezone)))
        .value("n")
        .await?;
    let used = used.unwrap_or(0);
    if !quota_applies(shop, now) {
        return Ok(BranchQuota {
            used,
            limit: None,
            warn: false,
            full: false,
        });
    }
    Ok(BranchQuota {
        used,
        limit: Some(FREE_ORDER_LIMIT),
        warn: used >= QUOTA_WARN_AT,
        full: used >= FREE_ORDER_LIMIT,
    })
}

/// Usage of the branch new staff orders go to: the active one, else the first.
pub async fn scope_quota(scope: &ShopScope) -> laravel::Result<Option<BranchQuota>> {
    let branch_id = match scope.active_branch_id {
        Some(id) => Some(id),
        None => {
            Branch::for_shop(scope)
                .order_by(Branch::id.asc())
                .value(Branch::id)
                .await?
        }
    };
    match branch_id {
        Some(id) => Ok(Some(branch_quota(&scope.shop, id).await?)),
        None => Ok(None),
    }
}

/// "YYYY-MM" of an instant in the shop's timezone.
fn period_of(at: Timestamp, tz: &str) -> String {
    let date = local_date(at, tz);
    format!("{:04}-{:02}", date.year(), date.month())
}

fn counter(shop_id: u64, branch_id: u64, period: &str) -> Condition {
    col("shop_id").eq(shop_id) & col("branch_id").eq(branch_id) & col("period").eq(period.to_owned())
}
