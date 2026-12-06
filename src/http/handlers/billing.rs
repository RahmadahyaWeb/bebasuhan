use laravel::auth::Authenticated;
use laravel::head::{self, Head, Robots};
use laravel::prelude::*;
use laravel::view::View;
use serde::Serialize;

use crate::actions::billing::{self, MAX_BILLED_BRANCHES, PRO_MONTHLY, PRO_YEARLY};
use crate::http::handlers::dashboard;
use crate::models::{InvoiceStatus, SubscriptionPayment, User};
use crate::support::format::{format_date_id, format_datetime_tz, local_date};
use crate::support::tenant::ShopScope;

#[derive(Serialize)]
struct InvoiceView {
    id: u64,
    number: String,
    status: InvoiceStatus,
    status_label: &'static str,
    period_label: &'static str,
    branch_count: i32,
    unit_price: i32,
    total: i32,
    created_label: String,
    expires_label: String,
    proof_uploaded_label: Option<String>,
    reject_reason: Option<String>,
}

fn invoice_view(inv: &SubscriptionPayment, tz: &str) -> InvoiceView {
    InvoiceView {
        id: inv.id,
        number: inv.number.clone(),
        status: inv.status,
        status_label: inv.status.label(),
        period_label: billing::period_label(inv.period),
        branch_count: inv.branch_count,
        unit_price: inv.unit_price,
        total: inv.total,
        created_label: format_date_id(local_date(inv.created_at, tz)),
        expires_label: format_datetime_tz(inv.expires_at, tz),
        proof_uploaded_label: inv.proof_uploaded_at.map(|t| format_datetime_tz(t, tz)),
        reject_reason: inv.reject_reason.clone(),
    }
}

/// Plan status, the open Pro invoice with QRIS / bank transfer and proof upload, and invoice history.
pub async fn show(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_owner(&user, session).await?;
    dashboard::share_chrome(&request, &user, &scope, "billing").await?;
    head::merge(Head::new().title("Paket & tagihan").robots(Robots::None));
    let pro = scope.shop.is_pro();
    let tz = scope.shop.timezone.clone();
    let summary = match (pro, scope.shop.pro_until) {
        (true, Some(until)) => format!(
            "Aktif sampai {}. Perpanjang kapan saja, masa aktif ditambah dari tanggal itu.",
            format_date_id(local_date(until, &tz))
        ),
        _ => "30 order per cabang per bulan, 1 cabang, kabar ke pelanggan lewat tombol WA dari HP toko.".to_owned(),
    };

    let overview = billing::overview(&scope).await?;
    let awaiting_payment = overview
        .open
        .as_ref()
        .filter(|i| i.status == InvoiceStatus::MenungguBayar);
    let (qris, bank) = match awaiting_payment {
        Some(inv) => (billing::invoice_qris(inv.total), billing::bank_account()),
        None => (None, None),
    };
    let last_rejected = match (&overview.open, overview.history.first()) {
        (None, Some(last)) if last.status == InvoiceStatus::Ditolak => Some(invoice_view(last, &tz)),
        _ => None,
    };
    let open = overview.open.as_ref().map(|i| invoice_view(i, &tz));
    let history: Vec<InvoiceView> = overview.history.iter().map(|i| invoice_view(i, &tz)).collect();
    let min_branches = overview.branch_count.max(1);

    Ok(view(
        "dashboard.billing.show",
        data! {
            pro,
            summary,
            open,
            last_rejected,
            history,
            min_branches,
            max_branches => MAX_BILLED_BRANCHES,
            price_monthly => PRO_MONTHLY,
            price_yearly => PRO_YEARLY,
            qris,
            bank,
        },
    ))
}
