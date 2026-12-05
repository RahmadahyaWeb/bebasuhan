use laravel::auth::Authenticated;
use laravel::head::{self, Head, Robots};
use laravel::prelude::*;
use laravel::view::View;

use crate::http::handlers::dashboard;
use crate::models::User;
use crate::support::format::{format_date_id, local_date};
use crate::support::tenant::ShopScope;

/// Plan status. Invoices, QRIS payment and proof upload land with T7.02.
pub async fn show(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_owner(&user, session).await?;
    dashboard::share_chrome(&request, &user, &scope, "billing").await?;
    head::merge(Head::new().title("Paket & tagihan").robots(Robots::None));
    let pro = scope.shop.is_pro();
    let tz = scope.shop.timezone.clone();
    let summary = match (pro, scope.shop.pro_until) {
        (true, Some(until)) => format!(
            "Aktif sampai {}. Perpanjang kapan saja, masa aktif ditambah dari tanggal itu.",
            format_date_id(local_date(until, &tz))
        ),
        _ => "30 order per cabang per bulan, 1 cabang, kabar ke pelanggan lewat tombol WA dari HP toko.".to_owned(),
    };
    Ok(view("dashboard.billing.show", data! { pro, summary }))
}
