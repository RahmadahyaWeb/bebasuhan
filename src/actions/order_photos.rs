use laravel::db;
use laravel::model::create;

use crate::models::{Order, OrderItem, OrderPhoto, OrderPhotoKind};
use crate::support::tenant::ShopScope;

/// Free plan cap: at most 3 after photos per order (PRD 2.4). Pro has no limit.
pub const FREE_AFTER_PHOTO_LIMIT: u64 = 3;

pub fn free_limit_message() -> String {
    format!(
        "Paket Gratis maksimal {FREE_AFTER_PHOTO_LIMIT} foto sesudah per order. Upgrade ke Pro untuk foto tanpa batas."
    )
}

/// Appends an after photo; the order row lock keeps parallel uploads from slipping past the Free cap.
pub async fn add_after_photo(
    scope: &ShopScope,
    order_id: u64,
    item_id: u64,
    path: String,
    share_allowed: bool,
) -> laravel::Result<Result<OrderPhoto, String>> {
    let is_pro = scope.shop.is_pro();
    db::transaction(async |_| {
        let Some(order) = Order::for_shop(scope)
            .filter(Order::id.eq(order_id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(Err("Order tidak ditemukan.".to_owned()));
        };
        let Some(item) = OrderItem::query()
            .filter(OrderItem::shop_id.eq(scope.shop_id) & OrderItem::order_id.eq(order.id) & OrderItem::id.eq(item_id))
            .first()
            .await?
        else {
            return Ok(Err("Item sepatu tidak ditemukan.".to_owned()));
        };
        if !is_pro {
            let existing = OrderPhoto::query()
                .filter(
                    OrderPhoto::shop_id.eq(scope.shop_id)
                        & OrderPhoto::order_id.eq(order.id)
                        & OrderPhoto::kind.eq(OrderPhotoKind::After),
                )
                .count()
                .await?;
            if existing >= FREE_AFTER_PHOTO_LIMIT {
                return Ok(Err(free_limit_message()));
            }
        }
        let photo = create!(OrderPhoto {
            shop: &scope.shop,
            order: &order,
            item: &item,
            kind: OrderPhotoKind::After,
            path,
            share_allowed,
            created_at: laravel::now(),
        })
        .await?;
        Ok(Ok(photo))
    })
    .await
}

pub async fn find_after_photo(scope: &ShopScope, order_id: u64, photo_id: u64) -> laravel::Result<Option<OrderPhoto>> {
    OrderPhoto::query()
        .filter(
            OrderPhoto::shop_id.eq(scope.shop_id)
                & OrderPhoto::order_id.eq(order_id)
                & OrderPhoto::id.eq(photo_id)
                & OrderPhoto::kind.eq(OrderPhotoKind::After),
        )
        .first()
        .await
}
