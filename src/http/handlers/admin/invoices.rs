use laravel::head::{self, Head, Robots};
use laravel::prelude::*;
use laravel::view::View;
use serde::Serialize;

use crate::actions::admin::{self, ADMIN_TZ};
use crate::actions::billing::period_label;
use crate::support::format::{format_datetime_tz, rupiah};

#[derive(Serialize)]
struct PendingInvoiceView {
    id: u64,
    number: String,
    total: String,
    shop_id: u64,
    shop_name: String,
    shop_slug: String,
    period_label: &'static str,
    branch_count: i32,
    proof_path: Option<String>,
    proof_uploaded_label: Option<String>,
}

/// Invoices whose proof waits for a check, oldest first. The proof-upload email links here.
pub async fn index() -> laravel::Result<View> {
    head::merge(Head::new().title("Tagihan · Super-admin").robots(Robots::None));
    let invoices: Vec<PendingInvoiceView> = admin::pending_invoices()
        .await?
        .into_iter()
        .map(|row| PendingInvoiceView {
            id: row.invoice.id,
            number: row.invoice.number.clone(),
            total: rupiah(i64::from(row.invoice.total)),
            shop_id: row.shop.id,
            shop_name: row.shop.name.clone(),
            shop_slug: row.shop.slug.clone(),
            period_label: period_label(row.invoice.period),
            branch_count: row.invoice.branch_count,
            proof_path: row.invoice.proof_path.clone(),
            proof_uploaded_label: row.invoice.proof_uploaded_at.map(|t| format_datetime_tz(t, ADMIN_TZ)),
        })
        .collect();
    Ok(view("admin.invoices", data! { invoices, admin_nav => "invoices" }))
}
