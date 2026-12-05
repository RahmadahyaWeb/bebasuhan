use laravel::auth::Authenticated;
use laravel::head::{self, Head, Robots};
use laravel::prelude::*;
use laravel::view::View;
use serde::Serialize;

use crate::actions::reviews;
use crate::http::handlers::dashboard;
use crate::models::User;
use crate::support::format::{format_date_id, local_date};
use crate::support::privacy::first_name;
use crate::support::tenant::ShopScope;

#[derive(Serialize)]
struct ReviewView {
    id: u64,
    name: String,
    rating: i32,
    comment: Option<String>,
    meta: String,
    hidden: bool,
}

/// Owner list including hidden reviews, plus the Google review QR frame downloads.
pub async fn index(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_owner(&user, session).await?;
    dashboard::share_chrome(&request, &user, &scope, "reviews").await?;
    head::merge(Head::new().title("Ulasan").robots(Robots::None));

    let tz = scope.shop.timezone.clone();
    let rows: Vec<ReviewView> = reviews::list(&scope)
        .await?
        .into_iter()
        .map(|r| ReviewView {
            id: r.review.id,
            name: first_name(&r.customer_name),
            rating: r.review.rating,
            comment: r.review.comment.clone(),
            meta: format!(
                "{} · {}{}",
                r.order_code,
                format_date_id(local_date(r.review.created_at, &tz)),
                if r.review.hidden { " · disembunyikan" } else { "" }
            ),
            hidden: r.review.hidden,
        })
        .collect();
    let visible: Vec<&ReviewView> = rows.iter().filter(|r| !r.hidden).collect();
    let average = (!visible.is_empty()).then(|| {
        let avg = visible.iter().map(|r| f64::from(r.rating)).sum::<f64>() / visible.len() as f64;
        format!("{:.1}", avg).trim_end_matches(".0").replace('.', ",")
    });
    let visible_count = visible.len();
    let hidden_count = rows.len() - visible_count;

    Ok(view(
        "dashboard.reviews.index",
        data! {
            rows,
            average,
            visible_count,
            hidden_count,
            has_place_id => scope.shop.google_place_id.as_deref().is_some_and(|p| !p.is_empty()),
            shop_name => scope.shop.name.clone(),
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct VisibilityForm {
    #[serde(default)]
    pub hidden: bool,
}

/// Sub-resource: a review's visibility on the shop page. The text and rating stay as the customer wrote them.
pub async fn update_visibility(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
    Valid(form): Valid<VisibilityForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    reviews::set_hidden(&scope, id, form.hidden).await?;
    Ok(redirect!(index).with(
        "status",
        if form.hidden {
            "Ulasan disembunyikan dari halaman toko."
        } else {
            "Ulasan tampil lagi di halaman toko."
        },
    ))
}
