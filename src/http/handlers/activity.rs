use laravel::auth::Authenticated;
use laravel::head::{self, Head, Robots};
use laravel::prelude::*;
use laravel::view::View;

use crate::actions::activity::{self, CATEGORIES};
use crate::http::handlers::dashboard;
use crate::models::User;
use crate::support::tenant::ShopScope;

#[laravel::query]
pub struct ActivityQuery {
    pub jenis: Option<String>,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<ActivityQuery>,
    request: Request,
) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_owner(&user, session).await?;
    dashboard::share_chrome(&request, &user, &scope, "activity").await?;
    head::merge(Head::new().title("Riwayat perubahan").robots(Robots::None));

    let category = query
        .jenis
        .filter(|j| CATEGORIES.iter().any(|(k, _)| k == j))
        .unwrap_or_else(|| "semua".to_owned());

    if !scope.shop.is_pro() {
        return Ok(view("dashboard.activity.index", data! { is_pro => false }));
    }

    let entries = activity::list_feed(&scope, &category, 150).await?;
    let filters: Vec<serde_json::Value> = CATEGORIES
        .iter()
        .map(|(key, label)| {
            serde_json::json!({
                "key": key,
                "label": label,
                "href": if *key == "semua" { "/riwayat".to_owned() } else { format!("/riwayat?jenis={key}") },
                "active": *key == category,
            })
        })
        .collect();

    Ok(view(
        "dashboard.activity.index",
        data! { is_pro => true, entries, filters, category },
    ))
}
