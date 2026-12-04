mod support;

use app::models::{OrderPhoto, OrderPhotoKind, Plan};
use app::services::uploads::UPLOADS_DISK;
use app::support::order_status::OrderStatus;
use laravel::http::client::Attachment;
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use support::{APP_HOST, order_with_pairs, shop_fixture, shop_host};

async fn upload_after(
    app: &Application,
    user: &app::models::User,
    order_id: u64,
    item_id: u64,
    share: bool,
) -> TestResponse {
    let item = item_id.to_string();
    let mut fields = vec![("item_id", item.as_str()), ("kind", "after"), ("from", "foto")];
    if share {
        fields.push(("share_allowed", "on"));
    }
    app.post(format!("/order/{order_id}/foto"))
        .header("host", APP_HOST)
        .acting_as(user)
        .attach("photo", Attachment::fake_image("after.png", 120, 120))
        .form(fields)
        .await
}

async fn after_count(order_id: u64) -> laravel::Result<u64> {
    OrderPhoto::query()
        .filter(OrderPhoto::order_id.eq(order_id) & OrderPhoto::kind.eq(OrderPhotoKind::After))
        .count()
        .await
}

#[laravel::test]
async fn free_shop_fourth_after_photo_is_rejected(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(UPLOADS_DISK)?;
    let fx = shop_fixture("after-free", "AFF", Plan::Gratis).await?;
    let (order, items) = order_with_pairs(&fx, &fx.branch, "AFF-AAAAA1", OrderStatus::Dicuci, 2).await?;

    for n in 0..3 {
        upload_after(&app, &fx.owner, order.id, items[n % 2].id, false)
            .await
            .assert_redirect_to(format!("/order/{}/foto", order.id));
    }
    upload_after(&app, &fx.owner, order.id, items[0].id, false)
        .await
        .assert_invalid(&["photo"]);
    assert_eq!(after_count(order.id).await?, 3);

    app.get(format!("/order/{}/foto", order.id))
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_ok()
        .assert_see("3 dari 3 foto di order ini (Gratis)")
        .assert_see("Batas paket Gratis");
    Ok(())
}

#[laravel::test]
async fn pro_shop_uploads_unlimited_and_share_toggle_drives_track_button(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(UPLOADS_DISK)?;
    let fx = shop_fixture("after-pro", "AFP", Plan::Pro).await?;
    let (order, items) = order_with_pairs(&fx, &fx.branch, "AFP-AAAAA1", OrderStatus::SiapDiambil, 1).await?;

    for _ in 0..4 {
        upload_after(&app, &fx.owner, order.id, items[0].id, false)
            .await
            .assert_redirect();
    }
    assert_eq!(after_count(order.id).await?, 4);

    // A before photo alone + non-shareable afters: no share button.
    app.post(format!("/order/{}/foto", order.id))
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .attach("photo", Attachment::fake_image("before.png", 120, 120))
        .form([("item_id", items[0].id.to_string().as_str()), ("kind", "before")])
        .await
        .assert_redirect();
    let track = format!("/t/{}", order.track_token);
    app.get(&track)
        .header("host", shop_host(&fx.shop))
        .await
        .assert_ok()
        .assert_dont_see("data-share-card");

    let photo = OrderPhoto::query()
        .filter(OrderPhoto::order_id.eq(order.id) & OrderPhoto::kind.eq(OrderPhotoKind::After))
        .first_or_fail()
        .await?;
    app.post(format!("/order/{}/foto/{}/bagikan", order.id, photo.id))
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form([("share_allowed", "on")])
        .await
        .assert_redirect_to(format!("/order/{}/foto", order.id));
    app.get(&track)
        .header("host", shop_host(&fx.shop))
        .await
        .assert_ok()
        .assert_see("Bagikan hasil")
        .assert_see("hasil-afp-aaaaa1-pasang-1.png");

    app.post(format!("/order/{}/foto/{}/hapus", order.id, photo.id))
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_redirect();
    assert_eq!(after_count(order.id).await?, 3);
    app.get(&track)
        .header("host", shop_host(&fx.shop))
        .await
        .assert_dont_see("data-share-card");

    // Another shop cannot touch these photos.
    let other = shop_fixture("after-other", "AFO", Plan::Pro).await?;
    app.get(format!("/order/{}/foto", order.id))
        .header("host", APP_HOST)
        .acting_as(&other.owner)
        .await
        .assert_not_found();
    Ok(())
}
