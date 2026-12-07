use app::models::{
    Branch, Customer, DeliveryKind, GalleryPhoto, LoyaltyMilestone, LoyaltyMode, LoyaltyProgram, LoyaltyRewardType,
    OpeningHours, Order, OrderSource, Plan, Review, Service, Shop, ShopPhoto,
};
use app::support::order_code::{new_order_code, new_track_token};
use app::support::order_status::OrderStatus;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn public_storefront_renders_all_sections_and_live_open_badge(app: Application) -> laravel::Result<()> {
    // 2026-12-07 03:00 UTC = 10:00 WIB (Asia/Jakarta), inside 09:00-18:00 open hours.
    app.travel_to("2026-12-07T03:00:00Z".parse::<laravel::time::Timestamp>()?);

    let pro_shop = create!(Shop {
        slug: "sepatu-pro",
        name: "Sepatu Pro",
        accent_color: "#16423c",
        timezone: "Asia/Jakarta",
        opening_hours: Some(OpeningHours::default_daily()),
        description: Some("Cuci sepatu terbaik di kota.".to_owned()),
        logo: Some("logo/abc12345678901234567890.webp".to_owned()),
        banner: Some("banner/def12345678901234567890.webp".to_owned()),
        instagram: Some("sepatu.pro".to_owned()),
        tiktok: Some("sepatupro".to_owned()),
        plan: Plan::Pro,
    })
    .await?;

    let branch = create!(Branch {
        shop: &pro_shop,
        name: "Cabang Utama",
        address: Some("Jl. Sudirman No. 10, Jakarta".to_owned()),
        whatsapp: Some("6281234567890".to_owned()),
    })
    .await?;

    let customer = create!(Customer {
        shop: &pro_shop,
        name: "Budi Santoso",
        phone: "6281122334455",
    })
    .await?;
    let order = create!(Order {
        shop: &pro_shop,
        branch: &branch,
        customer: &customer,
        code: new_order_code("SPR"),
        track_token: new_track_token(),
        source: OrderSource::Online,
        status: OrderStatus::Selesai,
        delivery: DeliveryKind::AntarSendiri,
        subtotal: 45_000,
        total: 45_000,
    })
    .await?;
    create!(Review {
        shop: &pro_shop,
        order: &order,
        customer: &customer,
        rating: 5,
        comment: Some("Sepatu bersih banget!".to_owned()),
    })
    .await?;

    create!(Service {
        shop: &pro_shop,
        name: "Deep Clean",
        price: 45_000,
        est_days: 3,
        active: true,
    })
    .await?;

    create!(GalleryPhoto {
        shop: &pro_shop,
        before_photo: "gallery/bef12345678901234567890.webp",
        after_photo: "gallery/aft12345678901234567890.webp",
        caption: Some("Sneakers putih bersih".to_owned()),
    })
    .await?;

    create!(ShopPhoto {
        shop: &pro_shop,
        photo: "gallery/shp12345678901234567890.webp",
        caption: Some("Area cuci bersih".to_owned()),
    })
    .await?;

    create!(LoyaltyProgram {
        shop: &pro_shop,
        active: true,
        mode: LoyaltyMode::PerPasang,
        target_stamps: 10,
        card_title: "Kartu Stempel Pro",
        card_columns: 5,
    })
    .await?;

    create!(LoyaltyMilestone {
        shop: &pro_shop,
        stamp_number: 5,
        badge_text: "20%",
        reward_type: LoyaltyRewardType::Persen,
        reward_value: 20,
        reward_label: "Diskon 20%",
    })
    .await?;

    app.get("/")
        .header("host", "sepatu-pro.localhost:8000")
        .await
        .assert_ok()
        .assert_see("Sepatu Pro")
        .assert_see("Buka sekarang")
        .assert_see("Deep Clean")
        .assert_see("Rp45.000")
        .assert_see("Kartu Stempel Pro")
        .assert_see("20%")
        .assert_see("Sneakers putih bersih")
        .assert_see("Tampilkan peta")
        .assert_see("Buka di Google Maps")
        .assert_see("Instagram @sepatu.pro")
        .assert_see("TikTok @sepatupro")
        .assert_see("Chat WA")
        .assert_see("Pesan sekarang")
        .assert_see("Sepatu bersih banget!")
        .assert_see("Budi")
        .assert_dont_see("Santoso")
        .assert_see("data-lightbox-dialog")
        .assert_dont_see("Dibuat dengan Bebasuhan");

    // 2026-12-07 14:00 UTC = 21:00 WIB -> closed now!
    app.travel_to("2026-12-07T14:00:00Z".parse::<laravel::time::Timestamp>()?);
    app.get("/")
        .header("host", "sepatu-pro.localhost:8000")
        .await
        .assert_ok()
        .assert_see("Tutup sekarang");

    // Free shop shows "Dibuat dengan Bebasuhan" badge and hides Pro loyalty preview.
    let free_shop = create!(Shop {
        slug: "sepatu-gratis",
        name: "Sepatu Gratis",
        accent_color: "#141414",
        timezone: "Asia/Jakarta",
        plan: Plan::Gratis,
    })
    .await?;
    create!(Branch {
        shop: &free_shop,
        name: "Pusat",
        whatsapp: Some("628111111111".to_owned()),
    })
    .await?;

    app.get("/")
        .header("host", "sepatu-gratis.localhost:8000")
        .await
        .assert_ok()
        .assert_see("Sepatu Gratis")
        .assert_see("Dibuat dengan");

    Ok(())
}
