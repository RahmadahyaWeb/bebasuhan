use laravel::auth::Auth;
use laravel::head::{self, Head, Robots};
use laravel::prelude::*;
use serde::Serialize;

use crate::actions::admin::{self, AdminShopRow};
use crate::actions::billing::period_label;
use crate::http::handlers::auth as auth_handler;
use crate::http::middleware::admin::share_chrome;
use crate::models::{Shop, User};
use crate::support::format::{format_date_id, format_datetime_tz, local_date, rupiah};

#[derive(Serialize)]
struct ShopRowView {
    id: u64,
    slug: String,
    name: String,
    suspended: bool,
    plan_line: String,
    branch_count: usize,
    orders_this_month: i64,
}

fn day(ts: laravel::time::Timestamp, tz: &str) -> String {
    format_date_id(local_date(ts, tz))
}

fn row_view(row: &AdminShopRow) -> ShopRowView {
    let shop = &row.shop;
    let plan_line = if shop.is_pro() {
        format!(
            "Pro sampai {}",
            shop.pro_until
                .map(|t| day(t, &shop.timezone))
                .unwrap_or_else(|| "-".to_owned())
        )
    } else {
        "Gratis".to_owned()
    };
    ShopRowView {
        id: shop.id,
        slug: shop.slug.clone(),
        name: shop.name.clone(),
        suspended: shop.is_suspended(),
        plan_line,
        branch_count: row.branch_count,
        orders_this_month: row.orders_this_month,
    }
}

/// All shops with plan, branches, this month's orders and Pro end. Served at `/` through `root::show`.
pub async fn index(auth: Auth<User>) -> laravel::Result<Response> {
    let Some(user) = auth.user().await? else {
        return Ok(redirect!(auth_handler::show_login).into_response());
    };
    share_chrome(&user).await?;
    head::merge(Head::new().title("Toko · Super-admin").robots(Robots::None));

    let rows = admin::list_shops().await?;
    let pro_count = rows.iter().filter(|r| r.shop.is_pro()).count();
    let shops: Vec<ShopRowView> = rows.iter().map(row_view).collect();

    Ok(view("admin.index", data! { shops, pro_count, admin_nav => "shops" }).into_response())
}

#[derive(Serialize)]
struct InvoiceRowView {
    number: String,
    created_label: String,
    period_label: &'static str,
    branch_count: i32,
    total: String,
    status_label: &'static str,
}

#[derive(Serialize)]
struct ShopDetailView {
    id: u64,
    name: String,
    slug: String,
    meta_line: String,
    owners_line: String,
    plan_line: String,
    suspended_line: Option<String>,
}

pub async fn show(Params(id): Params<u64>) -> laravel::Result<Response> {
    let Some(detail) = admin::shop_detail(id).await? else {
        return Err(laravel::abort(404));
    };
    let shop: &Shop = &detail.shop;
    let tz = shop.timezone.as_str();
    head::merge(Head::new().title("Detail toko · Super-admin").robots(Robots::None));

    let owners = detail
        .owners
        .iter()
        .map(|o| format!("{} ({})", o.name, o.email))
        .collect::<Vec<_>>()
        .join(", ");
    let mut plan_line = if shop.is_pro() {
        "Pro".to_owned()
    } else {
        "Gratis".to_owned()
    };
    if let Some(until) = shop.pro_until {
        let state = if shop.is_pro() { "aktif" } else { "terakhir" };
        plan_line.push_str(&format!(" · {state} sampai {}", day(until, tz)));
    }
    if let Some(period) = shop.pro_period {
        plan_line.push_str(&format!(" ({})", period_label(period)));
    }
    let suspended_line = shop.suspended_at.map(|at| {
        let mut line = format!("Ditangguhkan sejak {}", format_datetime_tz(at, tz));
        if let Some(reason) = &shop.suspend_reason {
            line.push_str(&format!(": {reason}"));
        }
        line
    });
    let shop_view = ShopDetailView {
        id: shop.id,
        name: shop.name.clone(),
        slug: shop.slug.clone(),
        meta_line: format!(
            "{} · {} cabang · dibuat {}",
            shop.slug,
            detail.branch_count,
            day(shop.created_at, tz)
        ),
        owners_line: if owners.is_empty() { "-".to_owned() } else { owners },
        plan_line,
        suspended_line,
    };
    let invoices: Vec<InvoiceRowView> = detail
        .invoices
        .iter()
        .map(|inv| InvoiceRowView {
            number: inv.number.clone(),
            created_label: day(inv.created_at, tz),
            period_label: period_label(inv.period),
            branch_count: inv.branch_count,
            total: rupiah(i64::from(inv.total)),
            status_label: admin_status_label(inv.status),
        })
        .collect();

    Ok(view(
        "admin.shop",
        data! { shop => shop_view, invoices, admin_nav => "shops" },
    )
    .into_response())
}

fn admin_status_label(status: crate::models::InvoiceStatus) -> &'static str {
    use crate::models::InvoiceStatus::*;
    match status {
        MenungguBayar => "Menunggu bayar",
        MenungguVerifikasi => "Menunggu verifikasi",
        Aktif => "Aktif",
        Ditolak => "Ditolak",
        Kedaluwarsa => "Kedaluwarsa",
    }
}
