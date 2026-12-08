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
use crate::support::format::{add_days, format_date_short_id, today_in};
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
    let max_day = r.days.iter().map(|d| d.revenue).max().unwrap_or(0).max(1);
    let days: Vec<_> = r
        .days
        .iter()
        .filter(|d| d.revenue > 0)
        .map(|d| data! { label => format_date_short_id(d.date), revenue => d.revenue, width => (d.revenue * 100 / max_day).max(2) })
        .collect();
    let monthly: Vec<_> = r
        .monthly
        .iter()
        .map(|(m, v)| data! { label => month_heading(m), revenue => *v })
        .collect();
    let services: Vec<_> = r
        .top_services
        .iter()
        .map(|s| data! { name => s.name.clone(), pairs => s.pairs, value => s.value })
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
                pay => u.order.pay_status.label(),
                total => u.order.total,
            }
        })
        .collect();
    let last = add_days(to, -1).to_string();
    let exports: Vec<_> = [
        ("orders", "Order"),
        ("customers", "Pelanggan"),
        ("expenses", "Pengeluaran"),
    ]
    .iter()
    .map(|(kind, name)| data! { label => *name, href => format!("/laporan/ekspor?type={kind}&from={from}&to={last}") })
    .collect();

    Ok(view(
        "dashboard.reports.index",
        data! {
            pro => true,
            description => format!("{label}{caption}"),
            month => from.to_string()[..7].to_owned(),
            from => from.to_string(),
            last,
            exports,
            revenue => r.revenue,
            expenses => r.expenses,
            net_profit => r.net_profit,
            orders => r.orders,
            pairs => r.pairs,
            days,
            monthly,
            services,
            per_branch,
            unpaid,
            unpaid_count => r.unpaid.len(),
            unpaid_total => r.unpaid_total,
        },
    ))
}
