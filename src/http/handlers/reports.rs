use laravel::auth::Authenticated;
use laravel::head::{self, Head, Robots};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::view::View;

use crate::actions::expenses::{Period, month_range};
use crate::actions::reports;
use crate::http::handlers::dashboard;
use crate::http::handlers::expenses::{month_heading, pick_month};
use crate::models::User;
use crate::support::format::{add_days, format_date_short_id, local_date, month_short_id, today_in};
use crate::support::tenant::ShopScope;

#[laravel::query]
pub struct ReportQuery {
    pub bulan: Option<String>,
    pub dari: Option<String>,
    pub sampai: Option<String>,
}

fn iso(raw: Option<&str>) -> Option<Date> {
    raw.filter(|s| s.len() == 10).and_then(|s| s.parse().ok())
}

/// `?dari&sampai` (inclusive) wins over `?bulan`; at most 366 days. Returns (from, to exclusive, label).
pub fn pick_period(query: &ReportQuery, today: Date) -> (Date, Date, String) {
    if let (Some(from), Some(last)) = (iso(query.dari.as_deref()), iso(query.sampai.as_deref()))
        && from <= last
    {
        let to = add_days(last, 1).min(add_days(from, 366));
        return (
            from,
            to,
            format!(
                "{} – {}",
                format_date_short_id(from),
                format_date_short_id(add_days(to, -1))
            ),
        );
    }
    let month = pick_month(query.bulan.as_deref(), today);
    let (from, to) = month_range(&month).unwrap_or((today, add_days(today, 1)));
    (from, to, month_heading(&month))
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<ReportQuery>,
    request: Request,
) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_owner(&user, session).await?;
    dashboard::share_chrome(&request, &user, &scope, "reports").await?;
    head::merge(Head::new().title("Laporan").robots(Robots::None));

    if !scope.shop.is_pro() {
        let t = reports::today(&scope, scope.active_branch_id).await?;
        return Ok(view(
            "dashboard.reports.index",
            data! { pro => false, date_label => format_date_short_id(t.date), revenue => t.revenue, orders => t.orders },
        ));
    }

    let today = today_in(&scope.shop.timezone);
    let (from, to, label) = pick_period(&query, today);
    let r = reports::report(
        &scope,
        Period {
            from,
            to,
            branch_id: scope.active_branch_id,
        },
    )
    .await?;
    let branches = scope.branches().await?;
    let caption = match scope
        .active_branch_id
        .and_then(|id| branches.iter().find(|b| b.id == id))
    {
        Some(b) => format!(" · Cabang {}", b.name),
        None if branches.len() > 1 => " · Semua cabang".to_owned(),
        None => String::new(),
    };
    let last_day = add_days(to, -1);
    let range_href = |a: Date, b: Date| format!("/laporan?dari={a}&sampai={b}");
    let this_month = today.first_of_month();
    let presets: Vec<_> = [
        ("Hari ini", today, add_days(today, 1)),
        ("7 hari", add_days(today, -6), add_days(today, 1)),
        ("30 hari", add_days(today, -29), add_days(today, 1)),
        ("Bulan ini", this_month, add_days(this_month.last_of_month(), 1)),
        ("Bulan lalu", add_days(this_month, -1).first_of_month(), this_month),
    ]
    .into_iter()
    .map(|(label, a, b)| data! { label, href => range_href(a, add_days(b, -1)), active => a == from && b == to })
    .collect();
    // Arrows step a whole month when the period is one, otherwise by the period's own length.
    let span = r.days.len() as i32;
    let whole_month = from.day() == 1 && to == add_days(from.last_of_month(), 1);
    let (prev, next) = if whole_month {
        let next_month = to;
        (
            format!("/laporan?bulan={}", &add_days(from, -1).to_string()[..7]),
            (next_month <= today).then(|| format!("/laporan?bulan={}", &next_month.to_string()[..7])),
        )
    } else {
        (
            range_href(add_days(from, -span), add_days(from, -1)),
            (to <= today).then(|| range_href(to, add_days(to, span - 1))),
        )
    };

    let mut months: Vec<(String, String, i64, i64)> = Vec::new();
    for d in &r.days {
        let key = d.date.to_string()[..7].to_owned();
        match months.last_mut() {
            Some(m) if m.0 == key => {
                m.2 += d.revenue;
                m.3 += d.expenses;
            }
            _ => months.push((key.clone(), month_heading(&key), d.revenue, d.expenses)),
        }
    }
    let monthly: Vec<_> = months
        .iter()
        .map(|(_, long, rev, exp)| data! { label => long.clone(), revenue => *rev, expenses => *exp })
        .collect();
    // Long periods chart by month so bars stay readable on a phone.
    let buckets: Vec<(String, String, i64, i64)> = if r.days.len() > 62 {
        months
            .into_iter()
            .map(|(k, long, rev, exp)| (month_short_id(k[5..].parse().unwrap_or(0)).to_owned(), long, rev, exp))
            .collect()
    } else {
        r.days
            .iter()
            .map(|d| {
                (
                    d.date.day().to_string(),
                    format_date_short_id(d.date),
                    d.revenue,
                    d.expenses,
                )
            })
            .collect()
    };
    let chart_max = nice_ceiling(buckets.iter().map(|b| b.2.max(b.3)).max().unwrap_or(0));
    let label_every = if buckets.len() > 12 { 7 } else { 1 };
    let chart: Vec<_> = buckets
        .iter()
        .enumerate()
        .map(|(i, (short, long, rev, exp))| {
            data! {
                short => short.clone(),
                long => long.clone(),
                show_label => (i % label_every == 0 && i + 3 <= buckets.len()) || i + 1 == buckets.len(),
                revenue => *rev,
                expenses => *exp,
                rev_h => if *rev > 0 { (rev * 100 / chart_max).max(2) } else { 0 },
                exp_h => if *exp > 0 { (exp * 100 / chart_max).max(2) } else { 0 },
            }
        })
        .collect();
    let has_activity = buckets.iter().any(|b| b.2 > 0 || b.3 > 0);
    let days: Vec<_> = r
        .days
        .iter()
        .rev()
        .filter(|d| d.revenue > 0 || d.expenses > 0)
        .map(|d| data! { label => format_date_short_id(d.date), revenue => d.revenue, expenses => d.expenses, net => d.revenue - d.expenses })
        .collect();
    let categories: Vec<_> = r
        .expense_categories
        .iter()
        .map(|(c, v)| data! { label => c.label(), total => *v, width => (v * 100 / r.expenses.max(1)).max(2) })
        .collect();
    let max_pairs = r.top_services.iter().map(|s| s.pairs).max().unwrap_or(0).max(1);
    let services: Vec<_> = r
        .top_services
        .iter()
        .take(10)
        .map(|s| data! { name => s.name.clone(), pairs => s.pairs, value => s.value, width => (s.pairs * 100 / max_pairs).max(2) })
        .collect();
    let per_branch: Vec<_> = r
        .per_branch
        .iter()
        .map(|b| data! { name => b.name.clone(), revenue => b.revenue, orders => b.orders, expenses => b.expenses, profit => b.profit })
        .collect();
    let unpaid: Vec<_> = r
        .unpaid
        .iter()
        .take(30)
        .map(|u| {
            data! {
                id => u.order.id,
                code => u.order.code.clone(),
                customer => u.customer_name.clone(),
                since => format_date_short_id(local_date(u.order.created_at, &scope.shop.timezone)),
                pay => u.order.pay_status.label(),
                total => u.order.total,
            }
        })
        .collect();
    let last = last_day.to_string();
    let exports: Vec<_> = [
        ("orders", "Order"),
        ("customers", "Pelanggan"),
        ("expenses", "Pengeluaran"),
    ]
    .iter()
    .map(|(kind, name)| data! { label => *name, href => format!("/laporan/ekspor?type={kind}&from={from}&to={last}") })
    .collect();
    let cash = &r.cash;
    let cash_view = data! {
        tracked => cash.since.is_some(),
        opening => cash.opening,
        capital => cash.capital,
        revenue => cash.revenue,
        expenses => cash.expenses,
        closing => cash.closing(),
        opening_label => format_date_short_id(from),
        closing_label => format_date_short_id(last_day.min(today)),
        // Only worth saying when the first capital falls inside the period.
        since => cash.since.filter(|s| *s > from).map(format_date_short_id),
        untracked => cash.untracked.clone(),
        // The first capital comes after this period: nothing to count yet.
        before_start => cash.since.is_some_and(|s| s >= to),
        total_in => cash.capital + cash.revenue,
        mutations => cash
            .mutations
            .iter()
            .rev()
            .map(|m| data! {
                date => format_date_short_id(m.date),
                label => m.label.clone(),
                detail => m.detail.clone(),
                branch => m.branch_name.clone(),
                href => m.order_id.map(|id| format!("/order/{id}/nota")),
                amount => m.amount,
                abs => m.amount.abs(),
                balance => m.balance,
            })
            .collect::<Vec<_>>(),
        first_label => cash.since.map(format_date_short_id),
    };

    Ok(view(
        "dashboard.reports.index",
        data! {
            pro => true,
            description => caption.trim_start_matches(" · ").to_owned(),
            period_label => label,
            presets,
            prev,
            next,
            month => from.to_string()[..7].to_owned(),
            from => from.to_string(),
            last,
            exports,
            cash => cash_view,
            chart,
            axis => [chart_max, chart_max / 2].map(rupiah_short),
            has_activity,
            by_month => r.days.len() > 62,
            categories,
            monthly,
            avg_ticket => if r.paid_orders > 0 { r.revenue / r.paid_orders } else { 0 },
            paid_orders => r.paid_orders,
            revenue_w => r.revenue * 100 / r.revenue.max(r.expenses).max(1),
            expenses_w => r.expenses * 100 / r.revenue.max(r.expenses).max(1),
            revenue => r.revenue,
            expenses => r.expenses,
            net_profit => r.net_profit,
            orders => r.orders,
            pairs => r.pairs,
            days,
            services,
            per_branch,
            unpaid,
            unpaid_count => r.unpaid.len(),
            unpaid_total => r.unpaid_total,
        },
    ))
}

/// Round a chart's top value up to 1, 2, 2.5 or 5 × 10ⁿ so the top and middle gridlines read as clean amounts.
fn nice_ceiling(max: i64) -> i64 {
    if max <= 0 {
        return 1;
    }
    let mut unit = 1_i64;
    while unit * 10 <= max {
        unit *= 10;
    }
    [1, 2, 5, 10]
        .into_iter()
        .map(|m| m * unit)
        .chain([unit * 5 / 2])
        .filter(|v| *v >= max)
        .min()
        .unwrap_or(unit * 10)
}

/// "Rp1,5 jt", "Rp750 rb": axis labels only, totals stay exact.
fn rupiah_short(amount: i64) -> String {
    let (value, unit) = match amount {
        a if a >= 1_000_000_000 => (a as f64 / 1e9, " M"),
        a if a >= 1_000_000 => (a as f64 / 1e6, " jt"),
        a if a >= 1_000 => (a as f64 / 1e3, " rb"),
        a => (a as f64, ""),
    };
    let text = format!("{value:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.').replace('.', ",");
    format!("Rp{text}{unit}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chart_axis_rounds_to_readable_amounts() {
        assert_eq!(nice_ceiling(0), 1);
        assert_eq!(nice_ceiling(1_400_000), 2_000_000);
        assert_eq!(nice_ceiling(2_100_000), 2_500_000);
        assert_eq!(nice_ceiling(30_000), 50_000);
        assert_eq!(nice_ceiling(100_000), 100_000);
        assert_eq!(rupiah_short(1_250_000), "Rp1,25 jt");
        assert_eq!(rupiah_short(2_500_000), "Rp2,5 jt");
        assert_eq!(rupiah_short(2_000_000), "Rp2 jt");
        assert_eq!(rupiah_short(750_000), "Rp750 rb");
        assert_eq!(rupiah_short(500), "Rp500");
    }
}
