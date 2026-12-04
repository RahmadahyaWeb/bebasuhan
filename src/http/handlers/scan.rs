use laravel::auth::Authenticated;
use laravel::head::{self, Head, Robots};
use laravel::prelude::*;
use laravel::view::View;
use serde::Serialize;

use crate::http::handlers::dashboard;
use crate::models::{Order, OrderItem, OrderPhoto, OrderPhotoKind, User};
use crate::services::uploads;
use crate::support::format::{format_datetime_tz, rupiah};
use crate::support::order_status::{label_of, load_shop_stages, status_options};
use crate::support::qr_label::{build_item_qr_code, parse_item_qr_payload};
use crate::support::tenant::ShopScope;

#[laravel::query]
pub struct ScanQuery {
    pub code: Option<String>,
}

#[derive(Serialize)]
struct PairLink {
    pair_no: i32,
    code: String,
    current: bool,
}

#[derive(Serialize)]
struct StatusOption {
    key: &'static str,
    label: String,
}

#[derive(Serialize)]
struct ScannedView {
    order_id: u64,
    code: String,
    canonical: String,
    customer_name: String,
    created_label: String,
    status_label: String,
    status_tone: &'static str,
    total_label: String,
    pay_label: &'static str,
    pair_no: i32,
    pair_count: usize,
    services_text: String,
    price_label: String,
    condition_note: Option<String>,
    before_photos: Vec<String>,
    pairs: Vec<PairLink>,
    options: Vec<StatusOption>,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<ScanQuery>,
    request: Request,
) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_active(&user, session).await?;
    dashboard::share_chrome(&request, &user, &scope, "scan").await?;
    head::merge(Head::new().title("Scan QR").robots(Robots::None));

    if !scope.shop.is_pro() {
        return Ok(view("dashboard.scan.index", data! { is_pro => false }));
    }

    let raw = query.code.unwrap_or_default().trim().to_owned();
    let scanned = if raw.is_empty() {
        None
    } else {
        find_scanned(&scope, &raw).await?
    };
    let not_found = (!raw.is_empty() && scanned.is_none()).then(|| raw.clone());

    Ok(view(
        "dashboard.scan.index",
        data! {
            is_pro => true,
            query => raw,
            not_found,
            scanned,
        },
    ))
}

/// Tenant- and branch-scoped lookup: a label from another shop simply reads as "not found".
async fn find_scanned(scope: &ShopScope, raw: &str) -> laravel::Result<Option<ScannedView>> {
    let Some(parsed) = parse_item_qr_payload(raw) else {
        return Ok(None);
    };
    let Some(order) = Order::for_list(scope)
        .with(Order::customer)
        .filter(Order::code.eq(&parsed.order_code))
        .first()
        .await?
    else {
        return Ok(None);
    };
    let items = OrderItem::query()
        .filter(OrderItem::shop_id.eq(scope.shop_id) & OrderItem::order_id.eq(order.id))
        .order_by(OrderItem::pair_no.asc())
        .get()
        .await?;
    let focused = match parsed.pair_no {
        Some(n) => items.iter().find(|i| i.pair_no == n),
        None => items.first(),
    };
    let Some(focused) = focused else {
        return Ok(None);
    };

    let token_query = format!("?t={}", order.track_token);
    let before_photos = OrderPhoto::query()
        .filter(
            OrderPhoto::shop_id.eq(scope.shop_id)
                & OrderPhoto::item_id.eq(focused.id)
                & OrderPhoto::kind.eq(OrderPhotoKind::Before),
        )
        .get()
        .await?
        .into_iter()
        .map(|p| format!("{}{token_query}", uploads::image_url(&p.path)))
        .collect();

    let stages = load_shop_stages(scope.shop_id).await?;
    let canonical = build_item_qr_code(&order.code, focused.pair_no);

    Ok(Some(ScannedView {
        order_id: order.id,
        canonical,
        customer_name: order.customer.name.clone(),
        created_label: format_datetime_tz(order.created_at, &scope.shop.timezone),
        status_label: label_of(&stages, order.status),
        status_tone: order.status.badge_tone(),
        total_label: rupiah(i64::from(order.total)),
        pay_label: order.pay_status.label(),
        pair_no: focused.pair_no,
        pair_count: items.len(),
        services_text: focused
            .services
            .0
            .iter()
            .map(|s| s.name.as_str())
            .collect::<Vec<_>>()
            .join(" + "),
        price_label: rupiah(i64::from(focused.price)),
        condition_note: focused.condition_note.clone(),
        before_photos,
        pairs: items
            .iter()
            .map(|i| PairLink {
                pair_no: i.pair_no,
                code: build_item_qr_code(&order.code, i.pair_no),
                current: i.id == focused.id,
            })
            .collect(),
        options: status_options(&stages, order.status)
            .into_iter()
            .map(|s| StatusOption {
                key: s.key_str,
                label: s.label,
            })
            .collect(),
        code: order.code,
    }))
}
