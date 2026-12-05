use std::collections::{BTreeMap, HashMap};

use laravel::time::civil::Date;

use crate::actions::expenses::{self, Period};
use crate::models::{Order, OrderItem, PayStatus};
use crate::support::format::{add_days, local_date, shop_day_start, today_in};
use crate::support::order_status::OrderStatus;
use crate::support::tenant::ShopScope;

const DEAD: [OrderStatus; 2] = [OrderStatus::Batal, OrderStatus::Ditolak];

pub struct DayRow {
    pub date: Date,
    pub revenue: i64,
    pub expenses: i64,
}

pub struct ServiceRow {
    pub name: String,
    pub pairs: i64,
    pub value: i64,
}

pub struct BranchRow {
    pub id: u64,
    pub name: String,
    pub revenue: i64,
    pub orders: i64,
    pub expenses: i64,
    pub profit: i64,
}

pub struct UnpaidRow {
    pub order: Order,
    pub customer_name: String,
}

pub struct Report {
    pub revenue: i64,
    pub paid_orders: i64,
    pub orders: i64,
    pub pairs: i64,
    pub expenses: i64,
    pub net_profit: i64,
    pub days: Vec<DayRow>,
    pub monthly: Vec<(String, i64)>,
    pub top_services: Vec<ServiceRow>,
    pub unpaid_total: i64,
    pub unpaid: Vec<UnpaidRow>,
    pub per_branch: Vec<BranchRow>,
}

fn base(scope: &ShopScope, branch_id: Option<u64>) -> laravel::db::Builder<Order> {
    let q = Order::query().filter(Order::shop_id.eq(scope.shop_id) & Order::status.is_not_in(DEAD));
    match branch_id {
        Some(b) => q.filter(Order::branch_id.eq(b)),
        None => q,
    }
}

/// Full Pro report (PRD E6). Revenue counts orders on the day they were paid (`paid_at`, shop timezone);
/// order and pair counts use the day the order came in. Owner only.
pub async fn report(scope: &ShopScope, period: Period) -> laravel::Result<Report> {
    scope.require_owner()?;
    if !scope.shop.is_pro() {
        return Err(laravel::abort(403));
    }
    let tz = scope.shop.timezone.as_str();
    let (start, end) = (shop_day_start(period.from, tz), shop_day_start(period.to, tz));

    let paid = base(scope, period.branch_id)
        .filter(Order::pay_status.eq(PayStatus::Lunas) & Order::paid_at.ge(start) & Order::paid_at.lt(end))
        .get()
        .await?;
    let created = base(scope, period.branch_id)
        .filter(Order::created_at.ge(start) & Order::created_at.lt(end))
        .get()
        .await?;
    // Receivables: accepted orders not paid yet, whatever the period (waiting online orders are not owed yet).
    let unpaid = base(scope, period.branch_id)
        .with(Order::customer)
        .filter(Order::pay_status.ne(PayStatus::Lunas) & Order::status.ne(OrderStatus::MenungguKonfirmasi))
        .order_by(Order::created_at.asc())
        .order_by(Order::id.asc())
        .get()
        .await?;
    let branches = scope.branches().await?;
    let exp = expenses::sums(scope, period).await?;
    let items = if created.is_empty() {
        Vec::new()
    } else {
        OrderItem::query()
            .filter(
                OrderItem::shop_id.eq(scope.shop_id)
                    & OrderItem::order_id.is_in(created.iter().map(|o| o.id).collect::<Vec<_>>()),
            )
            .get()
            .await?
    };

    let mut daily: HashMap<Date, i64> = HashMap::new();
    for o in &paid {
        if let Some(at) = o.paid_at {
            *daily.entry(local_date(at, tz)).or_default() += i64::from(o.total);
        }
    }
    let mut days = Vec::new();
    let mut d = period.from;
    while d < period.to {
        days.push(DayRow {
            date: d,
            revenue: daily.get(&d).copied().unwrap_or(0),
            expenses: exp.by_day.get(&d).copied().unwrap_or(0),
        });
        d = add_days(d, 1);
    }
    let mut monthly: BTreeMap<String, i64> = BTreeMap::new();
    for day in &days {
        *monthly.entry(day.date.to_string()[..7].to_owned()).or_default() += day.revenue;
    }

    // Each item (pair) counts once per service on it, valued at the snapshot price.
    let mut services: Vec<ServiceRow> = Vec::new();
    for item in &items {
        for s in item.services.iter() {
            match services.iter_mut().find(|r| r.name == s.name) {
                Some(r) => {
                    r.pairs += 1;
                    r.value += i64::from(s.price);
                }
                None => services.push(ServiceRow {
                    name: s.name.clone(),
                    pairs: 1,
                    value: i64::from(s.price),
                }),
            }
        }
    }
    services.sort_by(|a, b| b.pairs.cmp(&a.pairs).then(b.value.cmp(&a.value)));

    let revenue: i64 = paid.iter().map(|o| i64::from(o.total)).sum();
    let per_branch = branches
        .into_iter()
        .filter(|b| period.branch_id.is_none_or(|id| id == b.id))
        .map(|b| {
            let rev: i64 = paid
                .iter()
                .filter(|o| o.branch_id == b.id)
                .map(|o| i64::from(o.total))
                .sum();
            let ex = exp.by_branch.get(&b.id).copied().unwrap_or(0);
            BranchRow {
                id: b.id,
                revenue: rev,
                orders: created.iter().filter(|o| o.branch_id == b.id).count() as i64,
                expenses: ex,
                profit: rev - ex,
                name: b.name,
            }
        })
        .collect();

    Ok(Report {
        revenue,
        paid_orders: paid.len() as i64,
        orders: created.len() as i64,
        pairs: items.len() as i64,
        expenses: exp.total,
        net_profit: revenue - exp.total,
        days,
        monthly: monthly.into_iter().collect(),
        top_services: services,
        unpaid_total: unpaid.iter().map(|o| i64::from(o.total)).sum(),
        unpaid: unpaid
            .into_iter()
            .map(|o| UnpaidRow {
                customer_name: o.customer.name.clone(),
                order: o,
            })
            .collect(),
        per_branch,
    })
}

pub struct TodayReport {
    pub date: Date,
    pub orders: i64,
    pub revenue: i64,
}

/// Free plan: today only (orders that came in today, revenue paid today). Owner only.
pub async fn today(scope: &ShopScope, branch_id: Option<u64>) -> laravel::Result<TodayReport> {
    scope.require_owner()?;
    let tz = scope.shop.timezone.as_str();
    let date = today_in(tz);
    let (start, end) = (shop_day_start(date, tz), shop_day_start(add_days(date, 1), tz));
    let revenue = base(scope, branch_id)
        .filter(Order::pay_status.eq(PayStatus::Lunas) & Order::paid_at.ge(start) & Order::paid_at.lt(end))
        .get()
        .await?
        .iter()
        .map(|o| i64::from(o.total))
        .sum();
    let orders = base(scope, branch_id)
        .filter(Order::created_at.ge(start) & Order::created_at.lt(end))
        .count()
        .await? as i64;
    Ok(TodayReport { date, orders, revenue })
}
