use laravel::db;
use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};
use serde_json::json;

use crate::actions::wa_owner::{OwnerProEvent, notify_owner_pro_notice};
use crate::models::{AuditLog, Plan, Shop};
use crate::support::format::{format_date_id, local_date};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct PlanExpiryRun {
    pub downgraded: u64,
    pub notices: u64,
}

/// Pro past its end drops to Gratis without touching data; 7 days and 1 day before the end the owner
/// gets a WA notice, once per end date (PRD F2, C4). Every write is conditional on the end date the
/// run saw, so an admin approval extending Pro at the same moment wins and nothing is sent twice.
pub async fn run_plan_expiry() -> laravel::Result<PlanExpiryRun> {
    let now: Timestamp = laravel::now().into();
    let mut run = PlanExpiryRun::default();

    let expired = Shop::query()
        .filter(Shop::plan.eq(Plan::Pro) & Shop::pro_until.le(now))
        .get()
        .await?;
    for shop in expired {
        let done = db::transaction(async |_| {
            let changed = update!(Shop::query().filter(
                Shop::id.eq(shop.id) & Shop::plan.eq(Plan::Pro) & Shop::pro_until.le(now)
            ) {
                plan: Plan::Gratis,
            })
            .await?;
            if changed == 0 {
                return Ok(false);
            }
            create!(AuditLog {
                shop_id: Some(shop.id),
                actor_user_id: None::<u64>,
                action: "plan.expired".to_owned(),
                target_type: "shop".to_owned(),
                target_id: shop.id.to_string(),
                meta: Some(json!({ "proUntil": shop.pro_until.map(|t| t.to_string()) })),
                created_at: laravel::now(),
            })
            .await?;
            Ok(true)
        })
        .await?;
        run.downgraded += u64::from(done);
    }

    let soon = Shop::query()
        .filter(Shop::plan.eq(Plan::Pro) & Shop::pro_until.gt(now) & Shop::pro_until.le(now + (24 * 7).hours()))
        .get()
        .await?;
    for shop in soon {
        let Some(pro_until) = shop.pro_until else { continue };
        let last_day = pro_until <= now + 24.hours();
        let sent = db::transaction(async |_| {
            // Claiming the notice with a conditional UPDATE stops two runs from both sending it;
            // the 1-day notice also marks the 7-day one, so a late first run sends only one message.
            let changed = if last_day {
                update!(Shop::query()
                    .filter(Shop::id.eq(shop.id) & Shop::pro_until.eq(pro_until))
                    .filter(Shop::pro_notice1_for.is_null() | Shop::pro_notice1_for.ne(pro_until)) {
                    pro_notice1_for: Some(pro_until),
                    pro_notice7_for: Some(pro_until),
                })
                .await?
            } else {
                update!(Shop::query()
                    .filter(Shop::id.eq(shop.id) & Shop::pro_until.eq(pro_until))
                    .filter(Shop::pro_notice7_for.is_null() | Shop::pro_notice7_for.ne(pro_until)) {
                    pro_notice7_for: Some(pro_until),
                })
                .await?
            };
            if changed == 0 {
                return Ok(false);
            }
            let event = if last_day {
                OwnerProEvent::Expiring1d
            } else {
                OwnerProEvent::Expiring7d
            };
            let label = format_date_id(local_date(pro_until, &shop.timezone));
            notify_owner_pro_notice(shop.id, event, &label).await?;
            Ok(true)
        })
        .await?;
        run.notices += u64::from(sent);
    }

    Ok(run)
}
