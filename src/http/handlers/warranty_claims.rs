use laravel::auth::Authenticated;
use laravel::head::{self, Head, Robots};
use laravel::prelude::*;
use laravel::view::View;
use serde::Serialize;

use crate::http::handlers::dashboard;
use crate::models::{Order, User, WarrantyClaim};
use crate::services::uploads;
use crate::support::format::format_datetime_tz;
use crate::support::order_status::{OrderStatus, label_of, load_shop_stages};
use crate::support::tenant::ShopScope;

#[derive(Serialize)]
struct ClaimView {
    source_code: String,
    warranty_order_id: u64,
    warranty_code: String,
    status_label: String,
    status_tone: &'static str,
    waiting: bool,
    customer_name: String,
    created_label: String,
    reason: String,
    photo_url: Option<String>,
}

/// Owner and staff see claims; only the owner gets the "Atur masa garansi" shortcut.
pub async fn index(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_active(&user, session).await?;
    dashboard::share_chrome(&request, &user, &scope, "warranty").await?;
    head::merge(Head::new().title("Klaim garansi").robots(Robots::None));

    if !scope.shop.is_pro() {
        return Ok(view("dashboard.warranty.index", data! { is_pro => false }));
    }

    let stages = load_shop_stages(scope.shop_id).await?;
    let mut claims = Vec::new();
    for claim in WarrantyClaim::for_shop(&scope)
        .order_by(WarrantyClaim::created_at.desc())
        .order_by(WarrantyClaim::id.desc())
        .limit(100)
        .get()
        .await?
    {
        let Some(source) = Order::for_list(&scope)
            .with(Order::customer)
            .filter(Order::id.eq(claim.source_order_id))
            .first()
            .await?
        else {
            continue;
        };
        let Some(warranty) = Order::for_shop(&scope)
            .filter(Order::id.eq(claim.warranty_order_id))
            .first()
            .await?
        else {
            continue;
        };
        claims.push(ClaimView {
            source_code: source.code.clone(),
            warranty_order_id: warranty.id,
            status_label: label_of(&stages, warranty.status),
            status_tone: warranty.status.badge_tone(),
            waiting: warranty.status == OrderStatus::MenungguKonfirmasi,
            customer_name: source.customer.name.clone(),
            created_label: format_datetime_tz(claim.created_at, &scope.shop.timezone),
            photo_url: claim
                .photo_path
                .as_deref()
                .map(|p| format!("{}?t={}", uploads::image_url(p), warranty.track_token)),
            reason: claim.reason,
            warranty_code: warranty.code,
        });
    }

    Ok(view(
        "dashboard.warranty.index",
        data! {
            is_pro => true,
            is_owner => scope.is_owner(),
            warranty_days => scope.shop.warranty_days,
            claims,
        },
    ))
}
