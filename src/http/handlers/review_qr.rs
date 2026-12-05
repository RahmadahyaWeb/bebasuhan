use laravel::auth::Authenticated;
use laravel::http::StatusCode;
use laravel::prelude::*;

use crate::models::User;
use crate::services::review_qr::{self, QrFormat, QrShop};
use crate::services::uploads::read_image;
use crate::support::tenant::ShopScope;

#[laravel::query]
pub struct QrQuery {
    pub format: Option<String>,
}

/// Print-ready Google review QR frame: PNG, or PDF A5/A6. Owner only; needs the shop's Google Place ID.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<QrQuery>,
    session: Session,
) -> laravel::Result<Response> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    let Some(format) = query.format.as_deref().and_then(QrFormat::parse) else {
        return Ok((StatusCode::BAD_REQUEST, "Format tidak dikenal.").into_response());
    };
    let Some(place_id) = scope.shop.google_place_id.as_deref().filter(|p| !p.is_empty()) else {
        return Ok((StatusCode::BAD_REQUEST, "Isi Google Maps toko dulu di Pengaturan.").into_response());
    };
    let logo = match scope.shop.logo.as_deref() {
        Some(key) => read_image(key).await?,
        None => None,
    };
    let shop = QrShop {
        name: &scope.shop.name,
        place_id,
        logo: logo.as_deref(),
    };
    let (bytes, mime, ext) = match format {
        QrFormat::Png => (
            review_qr::render_png(&shop, review_qr::png_width())?,
            "image/png",
            "png",
        ),
        pdf => (review_qr::render_pdf(&shop, pdf)?, "application/pdf", "pdf"),
    };
    let disposition = format!(
        "attachment; filename=\"qr-ulasan-{}-{}.{ext}\"",
        scope.shop.slug,
        format.key()
    );
    Ok(bytes
        .with_headers([
            ("content-type", mime),
            ("content-disposition", disposition.as_str()),
            ("cache-control", "private, no-store"),
        ])
        .into_response())
}
