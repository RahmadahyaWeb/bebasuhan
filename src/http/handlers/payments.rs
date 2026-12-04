use laravel::auth::Authenticated;
use laravel::head::{self, Head, Robots};
use laravel::prelude::*;
use laravel::validation::invalid;
use laravel::view::View;
use serde::Serialize;

use crate::actions::payments::{self, PaymentOutcome};
use crate::config::janjiyan::JanjiyanConfig;
use crate::http::handlers::dashboard;
use crate::models::{Shop, User};
use crate::services::uploads;
use crate::support::format::{format_datetime_tz, rupiah};
use crate::support::host::shop_origin;
use crate::support::order_status::{label_of, load_shop_stages};
use crate::support::tenant::ShopScope;

#[laravel::input]
#[validate(authenticated)]
pub struct RejectProofForm {
    #[validate(
        required.message("Tulis alasan penolakan bukti."),
        min_length(3).message("Tulis alasan penolakan bukti (3 sampai 255 karakter)."),
        max_length(255).message("Tulis alasan penolakan bukti (3 sampai 255 karakter).")
    )]
    pub reason: String,
}

#[derive(Serialize)]
struct PendingPaymentView {
    order_id: u64,
    proof_id: u64,
    code: String,
    status_label: String,
    status_tone: &'static str,
    customer_name: String,
    customer_phone_display: String,
    total: i32,
    items_summary: String,
    proof_url: String,
    proof_uploaded_label: String,
    wa_href: String,
    wa_paid_href: String,
}

#[derive(Serialize)]
struct UnpaidOrderView {
    order_id: u64,
    code: String,
    status_label: String,
    status_tone: &'static str,
    customer_name: String,
    customer_phone_display: String,
    total: i32,
    items_summary: String,
    created_at_label: String,
    wa_paid_href: String,
}

fn format_phone_display(phone: &str) -> String {
    if let Some(rest) = phone.strip_prefix("62") {
        format!("0{rest}")
    } else {
        phone.to_owned()
    }
}

fn urlencoded(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char);
            }
            b' ' => out.push_str("%20"),
            other => {
                use std::fmt::Write;
                let _ = write!(out, "%{other:02X}");
            }
        }
    }
    out
}

fn track_base_for(request: &Request, shop: &Shop) -> String {
    let config = laravel::config();
    let root_domain = &config.section::<JanjiyanConfig>().root_domain;
    shop_origin(&request.origin(), root_domain, &shop.slug)
}

fn build_paid_wa_href(
    shop_name: &str,
    track_base: &str,
    code: &str,
    track_token: &str,
    customer_name: &str,
    customer_phone: &str,
    total: i32,
) -> String {
    let track_url = format!("{track_base}/t/{track_token}");
    let msg = format!(
        "Halo {}, pembayaran order {} sebesar {} di {} sudah kami terima (Lunas). Cek nota di: {}",
        customer_name,
        code,
        rupiah(i64::from(total)),
        shop_name,
        track_url
    );
    format!("https://wa.me/{}?text={}", customer_phone, urlencoded(&msg))
}

pub async fn index(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_active(&user, session).await?;
    dashboard::share_chrome(&request, &user, &scope, "payments");
    head::merge(Head::new().title("Konfirmasi bayar").robots(Robots::None));

    let stages = load_shop_stages(scope.shop_id).await?;
    let track_base = track_base_for(&request, &scope.shop);
    let raw_pending = payments::list_pending_payments(&scope, 100).await?;
    let raw_unpaid = payments::list_unpaid_orders(&scope, 100).await?;

    let pending_items: Vec<PendingPaymentView> = raw_pending
        .into_iter()
        .map(|row| {
            let wa_paid_href = build_paid_wa_href(
                &scope.shop.name,
                &track_base,
                &row.code,
                &row.track_token,
                &row.customer_name,
                &row.customer_phone,
                row.total,
            );
            PendingPaymentView {
                order_id: row.order_id,
                proof_id: row.proof_id,
                code: row.code,
                status_label: label_of(&stages, row.status),
                status_tone: row.status.badge_tone(),
                customer_name: row.customer_name,
                customer_phone_display: format_phone_display(&row.customer_phone),
                total: row.total,
                items_summary: row.items_summary,
                proof_url: uploads::image_url(&row.proof_path),
                proof_uploaded_label: format_datetime_tz(row.proof_uploaded_at, &scope.shop.timezone),
                wa_href: format!("https://wa.me/{}", row.customer_phone),
                wa_paid_href,
            }
        })
        .collect();

    let unpaid_items: Vec<UnpaidOrderView> = raw_unpaid
        .into_iter()
        .map(|row| {
            let wa_paid_href = build_paid_wa_href(
                &scope.shop.name,
                &track_base,
                &row.code,
                &row.track_token,
                &row.customer_name,
                &row.customer_phone,
                row.total,
            );
            UnpaidOrderView {
                order_id: row.order_id,
                code: row.code,
                status_label: label_of(&stages, row.status),
                status_tone: row.status.badge_tone(),
                customer_name: row.customer_name,
                customer_phone_display: format_phone_display(&row.customer_phone),
                total: row.total,
                items_summary: row.items_summary,
                created_at_label: format_datetime_tz(row.created_at, &scope.shop.timezone),
                wa_paid_href,
            }
        })
        .collect();

    Ok(view(
        "dashboard.payments.index",
        data! {
            pending_items,
            unpaid_items,
        },
    ))
}

pub async fn confirm_proof(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_active(&user, &session).await?;
    match payments::confirm_payment_proof(&scope, id).await? {
        PaymentOutcome::NotFound => Err(laravel::abort(404)),
        PaymentOutcome::Rejected(msg) => Ok(redirect!(index).with("error", msg)),
        PaymentOutcome::Ok { code, total } => Ok(redirect!(index).with(
            "status",
            format!("Pembayaran {} ({}) ditandai lunas.", code, rupiah(i64::from(total))),
        )),
    }
}

pub async fn reject_proof(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
    Valid(form): Valid<RejectProofForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_active(&user, &session).await?;
    match payments::reject_payment_proof(&scope, id, &form.reason).await? {
        PaymentOutcome::NotFound => Err(laravel::abort(404)),
        PaymentOutcome::Rejected(msg) => invalid!(reason => msg),
        PaymentOutcome::Ok { code, .. } => Ok(redirect!(index).with(
            "status",
            format!("Bukti bayar {code} ditolak. Pelanggan bisa unggah ulang."),
        )),
    }
}

pub async fn confirm_cash(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_active(&user, &session).await?;
    match payments::confirm_cash_payment(&scope, id).await? {
        PaymentOutcome::NotFound => Err(laravel::abort(404)),
        PaymentOutcome::Rejected(msg) => Ok(redirect!(index).with("error", msg)),
        PaymentOutcome::Ok { code, total } => Ok(redirect!(index).with(
            "status",
            format!(
                "Pembayaran tunai {} ({}) ditandai lunas.",
                code,
                rupiah(i64::from(total))
            ),
        )),
    }
}
