use laravel::db;
use laravel::model::create;

use crate::actions::audit;
use crate::models::{Customer, Order, Review, Shop};
use crate::support::order_code::is_valid_track_token;
use crate::support::order_status::OrderStatus;
use crate::support::tenant::ShopScope;

/// Public: one review per finished order, keyed by the track token on the shop's own host (PRD B2).
/// The answer never depends on the rating; the Google button is shown to everyone separately.
pub async fn submit_review(
    shop: &Shop,
    token: &str,
    rating: i32,
    comment: &str,
) -> laravel::Result<Result<(), &'static str>> {
    if !is_valid_track_token(token) {
        return Ok(Err("Link lacak tidak valid."));
    }
    if !(1..=5).contains(&rating) {
        return Ok(Err("Pilih 1 sampai 5 bintang."));
    }
    let comment = comment.trim();
    if comment.chars().count() > 500 {
        return Ok(Err("Komentar maksimal 500 karakter."));
    }
    let Some(order) = Order::query()
        .filter(Order::shop_id.eq(shop.id) & Order::track_token.eq(token))
        .first()
        .await?
    else {
        return Ok(Err("Order tidak ditemukan."));
    };
    if order.status != OrderStatus::Selesai {
        return Ok(Err("Ulasan bisa diberikan setelah order selesai."));
    }
    let customer = Customer::find_or_fail(order.customer_id).await?;
    let created = create!(Review {
        shop,
        order: &order,
        customer: &customer,
        rating,
        comment: (!comment.is_empty()).then(|| comment.to_owned()),
    })
    .await;
    match created {
        Ok(_) => Ok(Ok(())),
        Err(err) if db::is_unique_violation(&err) => Ok(Err("Kamu sudah memberi ulasan untuk order ini.")),
        Err(err) => Err(err),
    }
}

pub struct ReviewRow {
    pub review: Review,
    pub order_code: String,
    pub customer_name: String,
}

/// Owner list, hidden ones included.
pub async fn list(scope: &ShopScope) -> laravel::Result<Vec<ReviewRow>> {
    scope.require_owner()?;
    let reviews = Review::query()
        .with(Review::order)
        .with(Review::customer)
        .filter(Review::shop_id.eq(scope.shop_id))
        .order_by(Review::created_at.desc())
        .order_by(Review::id.desc())
        .get()
        .await?;
    Ok(reviews
        .into_iter()
        .map(|r| ReviewRow {
            order_code: r.order.code.clone(),
            customer_name: r.customer.name.clone(),
            review: r,
        })
        .collect())
}

/// Hide or show only: the text and rating are the customer's and stay as written (PRD B2).
pub async fn set_hidden(scope: &ShopScope, id: u64, hidden: bool) -> laravel::Result<()> {
    scope.require_owner()?;
    db::transaction(async |_| {
        let review = Review::query()
            .filter(Review::shop_id.eq(scope.shop_id) & Review::id.eq(id))
            .first_or_fail()
            .await?;
        Review::query()
            .filter(Review::shop_id.eq(scope.shop_id) & Review::id.eq(review.id))
            .update()
            .hidden(hidden)
            .await?;
        let action = if hidden { "review.hide" } else { "review.show" };
        audit::record(scope, action, "review", review.id, None).await?;
        Ok(())
    })
    .await
}
