use laravel::auth::Authenticated;
use laravel::head::{self, Head, Robots};
use laravel::model::update;
use laravel::prelude::*;
use laravel::view::View;
use serde::Serialize;

use crate::actions::order_photos::{self, FREE_AFTER_PHOTO_LIMIT};
use crate::http::handlers::dashboard;
use crate::models::{Order, OrderItem, OrderPhoto, OrderPhotoKind, OrderPolicy, User};
use crate::services::uploads;
use crate::support::order_status::{label_of, load_shop_stages};
use crate::support::tenant::ShopScope;

#[laravel::input]
#[validate(authenticated)]
pub struct ShareForm {
    #[serde(default)]
    pub share_allowed: bool,
}

#[derive(Serialize)]
struct PhotoView {
    id: u64,
    url: String,
    share_allowed: bool,
}

#[derive(Serialize)]
struct ItemView {
    id: u64,
    pair_no: i32,
    services_text: String,
    condition_note: Option<String>,
    before: Vec<PhotoView>,
    after: Vec<PhotoView>,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    request: Request,
) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_active(&user, session).await?;
    let order = Order::for_shop(&scope)
        .with(Order::customer)
        .filter(Order::id.eq(id))
        .first_or_fail()
        .await?;
    user.authorize(OrderPolicy::view, &order).await?;
    dashboard::share_chrome(&request, &user, &scope, "orders").await?;
    head::merge(Head::new().title(format!("Foto {}", order.code)).robots(Robots::None));

    let photos = OrderPhoto::query()
        .filter(OrderPhoto::shop_id.eq(scope.shop_id) & OrderPhoto::order_id.eq(order.id))
        .order_by(OrderPhoto::id.asc())
        .get()
        .await?;
    let token_query = format!("?t={}", order.track_token);
    let after_count = photos.iter().filter(|p| p.kind == OrderPhotoKind::After).count() as u64;
    let views_for = |item_id: u64, kind: OrderPhotoKind| -> Vec<PhotoView> {
        photos
            .iter()
            .filter(|p| p.item_id == item_id && p.kind == kind)
            .map(|p| PhotoView {
                id: p.id,
                url: format!("{}{token_query}", uploads::image_url(&p.path)),
                share_allowed: p.share_allowed,
            })
            .collect()
    };

    let items: Vec<ItemView> = OrderItem::query()
        .filter(OrderItem::shop_id.eq(scope.shop_id) & OrderItem::order_id.eq(order.id))
        .order_by(OrderItem::pair_no.asc())
        .get()
        .await?
        .into_iter()
        .map(|it| ItemView {
            id: it.id,
            pair_no: it.pair_no,
            services_text: it
                .services
                .0
                .iter()
                .map(|s| s.name.as_str())
                .collect::<Vec<_>>()
                .join(" + "),
            condition_note: it.condition_note.clone(),
            before: views_for(it.id, OrderPhotoKind::Before),
            after: views_for(it.id, OrderPhotoKind::After),
        })
        .collect();

    let stages = load_shop_stages(scope.shop_id).await?;
    let is_pro = scope.shop.is_pro();
    Ok(view(
        "dashboard.orders.photos",
        data! {
            order_id => order.id,
            code => order.code.clone(),
            customer_name => order.customer.name.clone(),
            status_label => label_of(&stages, order.status),
            status_tone => order.status.badge_tone(),
            items,
            is_pro,
            after_count,
            free_limit => FREE_AFTER_PHOTO_LIMIT,
            reached_cap => !is_pro && after_count >= FREE_AFTER_PHOTO_LIMIT,
        },
    ))
}

pub async fn update_share(
    Authenticated(user): Authenticated<User>,
    Params((id, photo_id)): Params<(u64, u64)>,
    session: Session,
    Valid(form): Valid<ShareForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_active(&user, &session).await?;
    let order = Order::for_shop(&scope).filter(Order::id.eq(id)).first_or_fail().await?;
    user.authorize(OrderPolicy::manage, &order).await?;
    let Some(mut photo) = order_photos::find_after_photo(&scope, order.id, photo_id).await? else {
        return Err(laravel::abort(404));
    };
    update!(photo {
        share_allowed: form.share_allowed
    })
    .await?;
    let msg = if form.share_allowed {
        "Foto dibagikan ke link lacak pelanggan."
    } else {
        "Foto disembunyikan dari link lacak pelanggan."
    };
    Ok(Redirect::to(format!("/order/{}/foto", order.id)).with("status", msg))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params((id, photo_id)): Params<(u64, u64)>,
    session: Session,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_active(&user, &session).await?;
    let order = Order::for_shop(&scope).filter(Order::id.eq(id)).first_or_fail().await?;
    user.authorize(OrderPolicy::manage, &order).await?;
    let Some(photo) = order_photos::find_after_photo(&scope, order.id, photo_id).await? else {
        return Err(laravel::abort(404));
    };
    let path = photo.path.clone();
    photo.delete().await?;
    uploads::delete_image(Some(&path)).await?;
    Ok(Redirect::to(format!("/order/{}/foto", order.id)).with("status", "Foto sesudah dihapus."))
}
