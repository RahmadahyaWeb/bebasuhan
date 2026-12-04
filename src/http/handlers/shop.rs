use laravel::head::{self, Head};
use laravel::prelude::*;
use laravel::view::View;

use crate::models::{Branch, Service, Shop};
use crate::support::host::Site;

pub async fn show(slug: String) -> laravel::Result<View> {
    let Some(shop) = Shop::first_where(Shop::slug.eq(&slug)).await? else {
        return Err(laravel::abort(404));
    };

    if shop.is_suspended() {
        return Err(laravel::abort(404));
    }

    let branches = Branch::query()
        .filter(Branch::shop_id.eq(shop.id))
        .order_by(Branch::id.asc())
        .get()
        .await?;

    let services = Service::query()
        .filter(Service::shop_id.eq(shop.id) & Service::active.eq(true))
        .order_by(Service::sort_order.asc())
        .order_by(Service::id.asc())
        .get()
        .await?;

    let primary_branch = branches.first().cloned();
    let shop_accent_color = shop.accent_color.clone();
    let description = shop
        .description
        .clone()
        .unwrap_or_else(|| format!("Layanan cuci sepatu {}.", shop.name));

    let hours_list = shop.opening_hours.as_ref().map(|h| {
        [
            ("Senin", &h.mon),
            ("Selasa", &h.tue),
            ("Rabu", &h.wed),
            ("Kamis", &h.thu),
            ("Jumat", &h.fri),
            ("Sabtu", &h.sat),
            ("Minggu", &h.sun),
        ]
        .into_iter()
        .map(|(label, day)| {
            let text = match day {
                Some(d) => format!("{} – {}", d.open, d.close),
                None => "Tutup".to_owned(),
            };
            serde_json::json!({ "label": label, "text": text, "is_open": day.is_some() })
        })
        .collect::<Vec<_>>()
    });

    head::merge(Head::new().title(&shop.name).description(description));

    Ok(view(
        "shop.show",
        data! {
            shop_accent_color,
            shop_name => shop.name,
            shop_slug => shop.slug,
            shop_description => shop.description,
            shop_timezone => shop.timezone,
            shop_instagram => shop.instagram,
            shop_tiktok => shop.tiktok,
            shop_plan => shop.plan,
            primary_branch,
            branches,
            services,
            hours_list,
        },
    ))
}

pub async fn track(Params(token): Params<String>) -> laravel::Result<Response> {
    let Site::Shop { slug } = crate::http::middleware::site::current_site() else {
        return Err(laravel::abort(404));
    };

    let Some(shop) = Shop::first_where(Shop::slug.eq(&slug)).await? else {
        return Err(laravel::abort(404));
    };

    if shop.is_suspended() || token.len() < 22 {
        return Err(laravel::abort(404));
    }

    // Order tracking table arrives in Phase 2 (T2.05 / T2.08); unknown tokens return 404.
    Err(laravel::abort(404))
}
