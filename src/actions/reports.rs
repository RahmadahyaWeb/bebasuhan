use std::collections::HashMap;

use laravel::time::Timestamp;
use laravel::time::civil::Date;

use crate::actions::expenses::{self, Period};
use crate::models::{CapitalEntry, Expense, ExpenseCategory, Order, OrderItem, PayStatus};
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

/// Cash on hand over a period. Each branch counts from its first capital entry: capital + paid orders − expenses.
#[derive(Default)]
pub struct CashFlow {
    pub opening: i64,
    pub capital: i64,
    pub revenue: i64,
    pub expenses: i64,
    /// Earliest first capital entry among the counted branches; `None` = no branch has capital yet.
    pub since: Option<Date>,
    pub untracked: Vec<String>,
    /// Every counted movement of the period, oldest first, with the balance after it.
    pub mutations: Vec<Mutation>,
}

pub struct Mutation {
    pub date: Date,
    pub at: Timestamp,
    pub label: String,
    pub detail: String,
    pub branch_name: String,
    pub order_id: Option<u64>,
    /// Positive = money in, negative = money out.
    pub amount: i64,
    pub balance: i64,
}

impl CashFlow {
    pub fn closing(&self) -> i64 {
        self.opening + self.capital + self.revenue - self.expenses
    }
}

pub struct Report {
    pub cash: CashFlow,
    pub expense_categories: Vec<(ExpenseCategory, i64)>,
    pub revenue: i64,
    pub paid_orders: i64,
    pub orders: i64,
    pub pairs: i64,
    pub expenses: i64,
    pub net_profit: i64,
    pub days: Vec<DayRow>,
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
        cash: cash_flow(scope, period).await?,
        expense_categories: exp.by_category,
        revenue,
        paid_orders: paid.len() as i64,
        orders: created.len() as i64,
        pairs: items.len() as i64,
        expenses: exp.total,
        net_profit: revenue - exp.total,
        days,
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

pub async fn cash_flow(scope: &ShopScope, period: Period) -> laravel::Result<CashFlow> {
    scope.require_owner()?;
    let entries = CapitalEntry::for_shop(scope).get().await?;
    let mut flow = CashFlow::default();
    for branch in scope.branches().await? {
        if period.branch_id.is_some_and(|id| id != branch.id) {
            continue;
        }
        let mine: Vec<&CapitalEntry> = entries.iter().filter(|e| e.branch_id == branch.id).collect();
        let Some(start) = mine.iter().map(|e| e.entry_date).min() else {
            flow.untracked.push(branch.name);
            continue;
        };
        flow.since = Some(flow.since.map_or(start, |s| s.min(start)));
        flow.opening += mine
            .iter()
            .filter(|e| e.entry_date < period.from)
            .map(|e| e.amount)
            .sum::<i64>()
            + paid_sum(scope, branch.id, start, period.from).await?
            - expense_sum(scope, branch.id, start, period.from).await?;
        let first_id = mine.iter().min_by_key(|e| (e.entry_date, e.id)).map(|e| e.id);
        for e in mine
            .iter()
            .filter(|e| e.entry_date >= period.from && e.entry_date < period.to)
        {
            flow.capital += e.amount;
            flow.mutations.push(Mutation {
                date: e.entry_date,
                at: e.created_at,
                label: if Some(e.id) == first_id {
                    "Modal awal"
                } else {
                    "Tambah modal"
                }
                .to_owned(),
                detail: e.note.clone().unwrap_or_default(),
                branch_name: branch.name.clone(),
                order_id: None,
                amount: e.amount,
                balance: 0,
            });
        }
        let counted_from = start.max(period.from);
        if counted_from >= period.to {
            continue;
        }
        let tz = scope.shop.timezone.as_str();
        let paid = base(scope, Some(branch.id))
            .with(Order::customer)
            .filter(
                Order::pay_status.eq(PayStatus::Lunas)
                    & Order::paid_at.ge(shop_day_start(counted_from, tz))
                    & Order::paid_at.lt(shop_day_start(period.to, tz)),
            )
            .get()
            .await?;
        for o in &paid {
            let Some(at) = o.paid_at else { continue };
            flow.revenue += i64::from(o.total);
            flow.mutations.push(Mutation {
                date: local_date(at, tz),
                at,
                label: format!("Order {}", o.code),
                detail: o.customer.name.clone(),
                branch_name: branch.name.clone(),
                order_id: Some(o.id),
                amount: i64::from(o.total),
                balance: 0,
            });
        }
        let spent = Expense::for_shop(scope)
            .filter(
                Expense::branch_id.eq(branch.id)
                    & Expense::expense_date.ge(counted_from)
                    & Expense::expense_date.lt(period.to),
            )
            .get()
            .await?;
        for e in spent {
            flow.expenses += i64::from(e.amount);
            flow.mutations.push(Mutation {
                date: e.expense_date,
                at: e.created_at,
                label: e.category.label().to_owned(),
                detail: e.note.unwrap_or_default(),
                branch_name: branch.name.clone(),
                order_id: None,
                amount: -i64::from(e.amount),
                balance: 0,
            });
        }
    }
    // Capital opens the day it is dated, before that day's orders and expenses.
    flow.mutations
        .sort_by_key(|m| (m.date, !(m.order_id.is_none() && m.amount > 0), m.at));
    let mut balance = flow.opening;
    for m in &mut flow.mutations {
        balance += m.amount;
        m.balance = balance;
    }
    Ok(flow)
}

/// Paid order totals of one branch whose payment landed on shop-local days `[from, to)`.
async fn paid_sum(scope: &ShopScope, branch_id: u64, from: Date, to: Date) -> laravel::Result<i64> {
    if from >= to {
        return Ok(0);
    }
    let tz = scope.shop.timezone.as_str();
    let sum: Option<i64> = base(scope, Some(branch_id))
        .filter(
            Order::pay_status.eq(PayStatus::Lunas)
                & Order::paid_at.ge(shop_day_start(from, tz))
                & Order::paid_at.lt(shop_day_start(to, tz)),
        )
        .sum(Order::total)
        .await?;
    Ok(sum.unwrap_or(0))
}

async fn expense_sum(scope: &ShopScope, branch_id: u64, from: Date, to: Date) -> laravel::Result<i64> {
    if from >= to {
        return Ok(0);
    }
    let sum: Option<i64> = Expense::for_shop(scope)
        .filter(Expense::branch_id.eq(branch_id) & Expense::expense_date.ge(from) & Expense::expense_date.lt(to))
        .sum(Expense::amount)
        .await?;
    Ok(sum.unwrap_or(0))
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
