mod support;

use app::models::Plan;
use app::support::order_status::OrderStatus;
use laravel::testing::prelude::*;
use support::{APP_HOST, order_with_pairs, shop_fixture, shop_host};

const LANDING_HOSTS: [&str; 3] = ["bebasuhan.com", "www.bebasuhan.com", "www.localhost:8000"];

#[laravel::test]
async fn landing_pricing_and_privacy_answer_on_the_root_domain_and_www(app: Application) {
    for host in LANDING_HOSTS {
        app.get("/")
            .header("host", host)
            .await
            .assert_ok()
            .assert_see("Satu link untuk toko cuci sepatumu:")
            .assert_see("Buat toko gratis")
            .assert_see("Rp129.000")
            .assert_see("Rp1.290.000")
            .assert_see("href=\"/privasi\"")
            .assert_see("\"@type\":\"FAQPage\"");
        app.get("/harga")
            .header("host", host)
            .await
            .assert_ok()
            .assert_see("Semua fitur")
            .assert_see("Rp129.000")
            .assert_see("Rp1.290.000")
            .assert_see("Soal pembayaran Pro");
        app.get("/privasi")
            .header("host", host)
            .await
            .assert_ok()
            .assert_see("Kebijakan Privasi")
            .assert_see("UU Nomor 27 Tahun 2022")
            .assert_see("Cloudflare, untuk alamat domain bebasuhan.com");
    }
}

#[laravel::test]
async fn pricing_and_privacy_are_not_served_on_other_hosts(app: Application) -> laravel::Result<()> {
    let fx = shop_fixture("harga-toko", "HRG", Plan::Gratis).await?;
    let shop = shop_host(&fx.shop);
    for host in [APP_HOST, "admin.bebasuhan.com", shop.as_str()] {
        app.get("/harga").header("host", host).await.assert_not_found();
        app.get("/privasi").header("host", host).await.assert_not_found();
    }
    Ok(())
}

#[laravel::test]
async fn storefront_and_tracking_link_to_privacy_and_free_badge_links_to_landing(
    app: Application,
) -> laravel::Result<()> {
    let free = shop_fixture("privasi-gratis", "PVG", Plan::Gratis).await?;
    let (order, _) = order_with_pairs(&free, &free.branch, "PVG-1", OrderStatus::Diterima, 1).await?;
    let host = shop_host(&free.shop);

    app.get("/")
        .header("host", &host)
        .await
        .assert_ok()
        .assert_see("href=\"http://www.localhost:8000/privasi\"")
        .assert_see("href=\"http://www.localhost:8000\"")
        .assert_see("Dibuat dengan");
    app.get(format!("/t/{}", order.track_token))
        .header("host", &host)
        .await
        .assert_ok()
        .assert_see("href=\"http://www.localhost:8000/privasi\"")
        .assert_see("Dibuat dengan");

    let pro = shop_fixture("privasi-pro", "PVP", Plan::Pro).await?;
    app.get("/")
        .header("host", shop_host(&pro.shop))
        .await
        .assert_ok()
        .assert_see("Kebijakan Privasi")
        .assert_dont_see("Dibuat dengan");
    Ok(())
}

#[laravel::test]
async fn session_hint_tells_only_landing_origins_whether_the_visitor_is_signed_in(
    app: Application,
) -> laravel::Result<()> {
    let fx = shop_fixture("hint-toko", "HNT", Plan::Gratis).await?;

    app.get("/session-hint")
        .header("host", APP_HOST)
        .header("origin", "https://www.bebasuhan.com")
        .await
        .assert_ok()
        .assert_see("\"signedIn\":false")
        .assert_header("access-control-allow-origin", "https://www.bebasuhan.com")
        .assert_header("access-control-allow-credentials", "true");

    app.get("/session-hint")
        .header("host", APP_HOST)
        .header("origin", "https://bebasuhan.com")
        .acting_as(&fx.owner)
        .await
        .assert_ok()
        .assert_see("\"signedIn\":true");

    for foreign in [
        "https://evil.example",
        "https://1-2-3-4.nip.io",
        "https://shop.bebasuhan.com",
    ] {
        app.get("/session-hint")
            .header("host", APP_HOST)
            .header("origin", foreign)
            .await
            .assert_ok()
            .assert_header_missing("access-control-allow-origin");
    }
    app.get("/session-hint")
        .header("host", APP_HOST)
        .header("origin", "http://www.localhost:8000")
        .await
        .assert_header("access-control-allow-origin", "http://www.localhost:8000");

    app.get("/session-hint")
        .header("host", "www.bebasuhan.com")
        .await
        .assert_not_found();
    Ok(())
}
