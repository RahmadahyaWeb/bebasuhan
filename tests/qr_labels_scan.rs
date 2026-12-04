mod support;

use app::models::{Order, Plan};
use app::support::order_status::OrderStatus;
use laravel::testing::prelude::*;
use support::{APP_HOST, order_with_pairs, shop_fixture};

#[laravel::test]
async fn pro_label_page_and_pdfs_render_per_pair(app: Application) -> laravel::Result<()> {
    let fx = shop_fixture("label-pro", "LBP", Plan::Pro).await?;
    let (order, _) = order_with_pairs(&fx, &fx.branch, "LBP-AAAAA1", OrderStatus::Dicuci, 3).await?;

    app.get(format!("/order/{}/label", order.id))
        .header("host", APP_HOST)
        .acting_as(&fx.staff)
        .await
        .assert_ok()
        .assert_see("Label QR LBP-AAAAA1")
        .assert_see("LBP-AAAAA1-3")
        .assert_see("3/3")
        .assert_see("Rina")
        .assert_dont_see("Rina Pelanggan")
        .assert_see("<svg");

    app.get(format!("/order/{}/label.pdf?format=thermal58", order.id))
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_ok()
        .assert_header("content-type", "application/pdf")
        .assert_see("%PDF-")
        .assert_see("/Count 3");

    app.get(format!("/order/{}/label.pdf?format=a4", order.id))
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_ok()
        .assert_header_contains("content-disposition", "label-lbp-aaaaa1-a4.pdf")
        .assert_see("/Count 1");
    Ok(())
}

#[laravel::test]
async fn labels_are_pro_only_and_tenant_scoped(app: Application) -> laravel::Result<()> {
    let free = shop_fixture("label-free", "LBF", Plan::Gratis).await?;
    let (free_order, _) = order_with_pairs(&free, &free.branch, "LBF-AAAAA1", OrderStatus::Dicuci, 1).await?;
    app.get(format!("/order/{}/label", free_order.id))
        .header("host", APP_HOST)
        .acting_as(&free.owner)
        .await
        .assert_not_found();
    app.get(format!("/order/{}/label.pdf", free_order.id))
        .header("host", APP_HOST)
        .acting_as(&free.owner)
        .await
        .assert_not_found();

    let pro = shop_fixture("label-pro-b", "LBB", Plan::Pro).await?;
    app.get(format!("/order/{}/label", free_order.id))
        .header("host", APP_HOST)
        .acting_as(&pro.owner)
        .await
        .assert_not_found();
    app.get(format!("/order/{}/label.pdf", free_order.id))
        .header("host", APP_HOST)
        .acting_as(&pro.owner)
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn scanner_opens_item_and_quick_status_returns_to_scan(app: Application) -> laravel::Result<()> {
    let fx = shop_fixture("scan-pro", "SCN", Plan::Pro).await?;
    let (order, _) = order_with_pairs(&fx, &fx.branch, "SCN-AAAAA1", OrderStatus::Dicuci, 2).await?;
    let other = shop_fixture("scan-other", "SCO", Plan::Pro).await?;
    order_with_pairs(&other, &other.branch, "SCO-AAAAA1", OrderStatus::Dicuci, 1).await?;

    app.get("/scan?code=http%3A%2F%2Fapp.localhost%3A8000%2Fscan%3Fcode%3Dscn-aaaaa1-2")
        .header("host", APP_HOST)
        .acting_as(&fx.staff)
        .await
        .assert_ok()
        .assert_see("Pasang 2 dari 2")
        .assert_see("SCN-AAAAA1")
        .assert_see("Ubah status order");

    // Another shop's label never resolves here.
    app.get("/scan?code=SCO-AAAAA1-1")
        .header("host", APP_HOST)
        .acting_as(&fx.staff)
        .await
        .assert_ok()
        .assert_see("tidak ditemukan di toko ini");

    app.post(format!("/order/{}/status", order.id))
        .header("host", APP_HOST)
        .acting_as(&fx.staff)
        .form([("status", "siap_diambil"), ("from", "scan"), ("code", "SCN-AAAAA1-2")])
        .await
        .assert_redirect_to("/scan?code=SCN-AAAAA1-2");
    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::SiapDiambil);

    // A tampered return code is normalized, never followed as a path.
    app.post(format!("/order/{}/status", order.id))
        .header("host", APP_HOST)
        .acting_as(&fx.staff)
        .form([("status", "dicuci"), ("from", "scan"), ("code", "//evil.example/x")])
        .await
        .assert_redirect_to("/scan?code=SCN-AAAAA1");

    let free = shop_fixture("scan-free", "SCF", Plan::Gratis).await?;
    app.get("/scan")
        .header("host", APP_HOST)
        .acting_as(&free.owner)
        .await
        .assert_ok()
        .assert_see("paket Pro");
    Ok(())
}
