use laravel::auth::Authenticated;
use laravel::head::{self, Head, Robots};
use laravel::prelude::*;
use laravel::view::View;

use crate::config::janjiyan::JanjiyanConfig;
use crate::http::handlers;
use crate::models::{Order, OrderItem, OrderPolicy, User};
use crate::services::label_pdf::{ItemLabel, LabelFormat, render_labels_pdf};
use crate::services::qris::render_qr_svg;
use crate::support::host::app_origin;
use crate::support::privacy::first_name;
use crate::support::qr_label::{build_item_qr_code, build_item_scan_url};
use crate::support::tenant::ShopScope;

#[laravel::query]
pub struct LabelQuery {
    pub format: Option<String>,
}

/// Label QR is Pro (PRD 2.4); Gratis and foreign orders both get a 404.
async fn load_labels(
    user: &User,
    request: &Request,
    id: u64,
) -> laravel::Result<Option<(ShopScope, Order, Vec<ItemLabel>)>> {
    let scope = ShopScope::resolve_active(user, request.session()?).await?;
    if !scope.shop.is_pro() {
        return Ok(None);
    }
    let Some(order) = Order::for_shop(&scope)
        .with(Order::customer)
        .filter(Order::id.eq(id))
        .first()
        .await?
    else {
        return Ok(None);
    };
    user.authorize(OrderPolicy::view, &order).await?;

    let items = OrderItem::query()
        .filter(OrderItem::shop_id.eq(scope.shop_id) & OrderItem::order_id.eq(order.id))
        .order_by(OrderItem::pair_no.asc())
        .get()
        .await?;
    let config = laravel::config();
    let origin = app_origin(&request.origin(), &config.section::<JanjiyanConfig>().root_domain);
    let customer_first_name = first_name(&order.customer.name);
    let total_pairs = items.len();

    let labels = items
        .into_iter()
        .map(|item| ItemLabel {
            item_id: item.id,
            pair_no: item.pair_no,
            total_pairs,
            order_code: order.code.clone(),
            item_code: build_item_qr_code(&order.code, item.pair_no),
            customer_first_name: customer_first_name.clone(),
            services_text: item
                .services
                .0
                .iter()
                .map(|s| s.name.as_str())
                .collect::<Vec<_>>()
                .join(" + "),
            condition_note: item.condition_note,
            scan_url: build_item_scan_url(&origin, &order.code, item.pair_no),
        })
        .collect();
    Ok(Some((scope, order, labels)))
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    request: Request,
) -> laravel::Result<View> {
    let Some((scope, order, labels)) = load_labels(&user, &request, id).await? else {
        return Ok(handlers::not_found_page("label", "Label tidak ditemukan"));
    };
    head::merge(
        Head::new()
            .title(format!("Label QR {} · {}", order.code, scope.shop.name))
            .robots(Robots::None),
    );
    let qr_svgs: Vec<String> = labels
        .iter()
        .map(|l| render_qr_svg(&l.scan_url, 136).unwrap_or_default())
        .collect();

    Ok(view(
        "dashboard.orders.label",
        data! {
            shop_name => scope.shop.name.clone(),
            order_id => order.id,
            order_code => order.code,
            labels,
            qr_svgs,
        },
    ))
}

pub async fn pdf(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Query(query): Query<LabelQuery>,
    request: Request,
) -> laravel::Result<Response> {
    let (scope, order, labels) = load_labels(&user, &request, id).await?.or_abort(404)?;
    let format = LabelFormat::parse(query.format.as_deref());
    let bytes = render_labels_pdf(&labels, &scope.shop.name, format);
    let suffix = if format == LabelFormat::A4 { "a4" } else { "58mm" };
    let disposition = format!("inline; filename=\"label-{}-{suffix}.pdf\"", order.code.to_lowercase());

    Ok(bytes
        .with_headers([
            ("content-type", "application/pdf"),
            ("content-disposition", disposition.as_str()),
            ("cache-control", "private, no-store"),
        ])
        .into_response())
}
