use app::models::{Branch, GalleryPhoto, MAX_SHOP_PHOTOS, Service, Shop, ShopMember, ShopPhoto, ShopRole, User};
use app::services::uploads::UPLOADS_DISK;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;

async fn create_owner_shop(slug: &str, name: &str) -> laravel::Result<(User, Shop)> {
    let user = User::factory().create().await?;
    let shop = create!(Shop {
        slug,
        name,
        accent_color: "#16423c",
        timezone: "Asia/Jakarta",
        order_prefix: "TST",
    })
    .await?;
    create!(Branch {
        shop: &shop,
        name: format!("{name} Pusat"),
        whatsapp: Some("6281234567890".to_owned()),
    })
    .await?;
    create!(ShopMember {
        shop: &shop,
        user: &user,
        role: ShopRole::Owner,
    })
    .await?;
    Ok((user, shop))
}

#[laravel::test]
async fn owner_can_crud_services_and_changes_reflect_on_storefront(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(UPLOADS_DISK)?;
    let (owner_a, shop_a) = create_owner_shop("toko-a", "Toko A").await?;
    let (owner_b, _shop_b) = create_owner_shop("toko-b", "Toko B").await?;

    // Create service with photo.
    app.post("/layanan")
        .header("host", "app.localhost:8000")
        .acting_as(&owner_a)
        .attach("photo", Attachment::fake_image("shoe.png", 320, 320))
        .form([
            ("name", "Deep Clean Pro"),
            ("price", "45000"),
            ("est_days", "4"),
            ("active", "on"),
        ])
        .await
        .assert_redirect_to("/layanan");

    let service = Service::query()
        .filter(Service::shop_id.eq(shop_a.id))
        .first_or_fail()
        .await?;
    assert_eq!(service.name, "Deep Clean Pro");
    assert_eq!(service.price, 45_000);
    assert!(service.active);
    let photo_key = service.photo.clone().expect("service photo saved");
    disk.assert_exists(&photo_key).await;

    // Storefront reflects active service.
    app.get("/")
        .header("host", "toko-a.localhost:8000")
        .await
        .assert_ok()
        .assert_see("Deep Clean Pro")
        .assert_see("Rp45.000");

    // Cross-tenant access returns 404.
    app.get(format!("/layanan/{}", service.id))
        .header("host", "app.localhost:8000")
        .acting_as(&owner_b)
        .await
        .assert_not_found();

    // Update service: disable active toggle.
    app.post(format!("/layanan/{}", service.id))
        .header("host", "app.localhost:8000")
        .acting_as(&owner_a)
        .form([("name", "Deep Clean Pro"), ("price", "50000"), ("est_days", "5")])
        .await
        .assert_redirect_to("/layanan");

    // Inactive service is hidden on storefront.
    app.get("/")
        .header("host", "toko-a.localhost:8000")
        .await
        .assert_ok()
        .assert_dont_see("Deep Clean Pro");

    // Create second service and test reorder.
    app.post("/layanan")
        .header("host", "app.localhost:8000")
        .acting_as(&owner_a)
        .form([
            ("name", "Fast Clean"),
            ("price", "25000"),
            ("est_days", "1"),
            ("active", "on"),
        ])
        .await
        .assert_redirect_to("/layanan");

    let second = Service::query()
        .filter(Service::shop_id.eq(shop_a.id) & Service::name.eq("Fast Clean"))
        .first_or_fail()
        .await?;

    app.post(format!("/layanan/{}/urutan", second.id))
        .header("host", "app.localhost:8000")
        .acting_as(&owner_a)
        .form([("dir", "up")])
        .await
        .assert_redirect_to("/layanan");

    let reloaded = Service::find_or_fail(second.id).await?;
    assert_eq!(reloaded.sort_order, 0);

    // Delete service cleans up photo.
    app.post(format!("/layanan/{}/hapus", service.id))
        .header("host", "app.localhost:8000")
        .acting_as(&owner_a)
        .await
        .assert_redirect_to("/layanan");

    assert!(Service::find(service.id).await?.is_none());
    disk.assert_missing(&photo_key).await;

    Ok(())
}

#[laravel::test]
async fn owner_can_crud_before_after_gallery_and_shop_banner(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(UPLOADS_DISK)?;
    let (owner_a, shop_a) = create_owner_shop("toko-galeri", "Toko Galeri").await?;
    let (owner_b, _) = create_owner_shop("toko-lain", "Toko Lain").await?;

    app.post("/galeri")
        .header("host", "app.localhost:8000")
        .acting_as(&owner_a)
        .attach("before", Attachment::fake_image("before.png", 320, 320))
        .attach("after", Attachment::fake_image("after.png", 320, 320))
        .form([("caption", "Jordan 1 bersih total")])
        .await
        .assert_redirect_to("/galeri");

    let item = GalleryPhoto::query()
        .filter(GalleryPhoto::shop_id.eq(shop_a.id))
        .first_or_fail()
        .await?;
    disk.assert_exists(&item.before_photo).await;
    disk.assert_exists(&item.after_photo).await;

    // Upload banner + update profile.
    app.post("/profil")
        .header("host", "app.localhost:8000")
        .acting_as(&owner_a)
        .attach("banner", Attachment::fake_image("banner.png", 640, 360))
        .attach("logo", Attachment::fake_image("logo.png", 240, 240))
        .form([
            ("name", "Toko Galeri"),
            ("order_prefix", "TGL"),
            ("accent_color", "#16423c"),
            ("whatsapp", "081234567890"),
            ("description", "Spesialis sepatu putih"),
            ("instagram", "@tokogaleri"),
        ])
        .await
        .assert_redirect_to("/profil");

    let updated_shop = Shop::find_or_fail(shop_a.id).await?;
    let banner_key = updated_shop.banner.expect("banner saved");
    let logo_key = updated_shop.logo.expect("logo saved");
    disk.assert_exists(&banner_key).await;
    disk.assert_exists(&logo_key).await;

    app.get("/")
        .header("host", "toko-galeri.localhost:8000")
        .await
        .assert_ok()
        .assert_see("Jordan 1 bersih total")
        .assert_see(&banner_key)
        .assert_see(&logo_key)
        .assert_see("Spesialis sepatu putih");

    // Cross-tenant edit returns 404.
    app.get(format!("/galeri/{}", item.id))
        .header("host", "app.localhost:8000")
        .acting_as(&owner_b)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn shop_photos_enforce_24_photo_limit_and_reflect_on_storefront(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(UPLOADS_DISK)?;
    let (owner, shop) = create_owner_shop("toko-foto", "Toko Foto").await?;

    for idx in 0..MAX_SHOP_PHOTOS {
        create!(ShopPhoto {
            shop: &shop,
            photo: format!("gallery/seedphoto{idx:013}.webp"),
            caption: Some(format!("Foto #{idx}")),
            sort_order: idx as i32,
        })
        .await?;
    }

    // 25th photo must be rejected.
    app.post("/foto-toko")
        .from("/foto-toko/baru")
        .header("host", "app.localhost:8000")
        .acting_as(&owner)
        .attach("photo", Attachment::fake_image("extra.png", 320, 320))
        .form([("caption", "Foto ke-25")])
        .await
        .assert_redirect_back_with_errors(&["photo"]);

    assert_eq!(
        ShopPhoto::query()
            .filter(ShopPhoto::shop_id.eq(shop.id))
            .count()
            .await?,
        MAX_SHOP_PHOTOS
    );

    // Storefront shows shop photos.
    app.get("/")
        .header("host", "toko-foto.localhost:8000")
        .await
        .assert_ok()
        .assert_see("Foto toko");

    Ok(())
}
