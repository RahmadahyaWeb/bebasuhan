mod support;

use app::actions::quota;
use app::models::{Branch, Order, Plan, Service, Shop};
use app::support::format::today_in;
use app::support::order_status::OrderStatus;
use laravel::db::{self, col, values};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use support::{APP_HOST, ShopFixture, order_with_pairs, shop_fixture, shop_host};

fn this_month(shop: &Shop) -> String {
    today_in(&shop.timezone).to_string()[..7].to_owned()
}

async fn set_used(shop: &Shop, branch: &Branch, period: &str, n: i32) -> laravel::Result<()> {
    db::table("usage_counters")
        .insert(values! { shop_id: shop.id, branch_id: branch.id, period: period.to_owned(), n: n })
        .await?;
    Ok(())
}

async fn used(shop: &Shop, branch: &Branch, period: &str) -> laravel::Result<Option<i32>> {
    db::table("usage_counters")
        .filter(col("shop_id").eq(shop.id) & col("branch_id").eq(branch.id) & col("period").eq(period.to_owned()))
        .value("n")
        .await
}

async fn order_count(shop: &Shop) -> laravel::Result<u64> {
    Order::query().filter(Order::shop_id.eq(shop.id)).count().await
}

async fn deep_clean(shop: &Shop) -> laravel::Result<Service> {
    create!(Service {
        shop: shop,
        name: "Deep Clean",
        price: 40_000,
        est_days: 3,
        active: true,
    })
    .await
}

async fn staff_order(app: &Application, fx: &ShopFixture, service: &Service) -> laravel::testing::TestResponse {
    let sid = service.id.to_string();
    app.post("/order/baru")
        .header("host", APP_HOST)
        .from("/order/baru")
        .acting_as(&fx.owner)
        .form([
            ("name", "Rina"),
            ("phone", "081234500001"),
            ("pairs[0][service_ids][]", sid.as_str()),
        ])
        .await
}

async fn online_order(app: &Application, fx: &ShopFixture, service: &Service) -> laravel::testing::TestResponse {
    let qty_key = format!("quantities[{}]", service.id);
    app.post("/pesan")
        .from("/pesan")
        .header("host", shop_host(&fx.shop))
        .form([
            (qty_key.as_str(), "1"),
            ("delivery", "antar_sendiri"),
            ("name", "Budi"),
            ("phone", "081999888777"),
        ])
        .await
}

#[laravel::test]
async fn staff_31st_order_is_rejected_and_cancelling_restores_the_slot(app: Application) -> laravel::Result<()> {
    let fx = shop_fixture("kuota-staf", "KST", Plan::Gratis).await?;
    let service = deep_clean(&fx.shop).await?;
    let period = this_month(&fx.shop);
    set_used(&fx.shop, &fx.branch, &period, 29).await?;

    // 30th order passes.
    staff_order(&app, &fx, &service).await.assert_redirect();
    assert_eq!(used(&fx.shop, &fx.branch, &period).await?, Some(30));
    let thirtieth = Order::query()
        .filter(Order::shop_id.eq(fx.shop.id))
        .first_or_fail()
        .await?;

    // 31st is refused and nothing is saved.
    staff_order(&app, &fx, &service)
        .await
        .assert_redirect_back_with_errors(&["pairs"]);
    assert_eq!(order_count(&fx.shop).await?, 1);
    assert_eq!(used(&fx.shop, &fx.branch, &period).await?, Some(30));

    // The input page is locked at 30/30.
    app.get("/order/baru")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_ok()
        .assert_see("Batas 30 order bulan ini sudah tercapai")
        .assert_dont_see("action=\"/order/baru\"");

    // Cancelling gives the slot back, so the next order passes.
    app.post(format!("/order/{}/status", thirtieth.id))
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form([("status", "batal")])
        .await
        .assert_redirect();
    assert_eq!(used(&fx.shop, &fx.branch, &period).await?, Some(29));
    staff_order(&app, &fx, &service).await.assert_redirect();
    assert_eq!(order_count(&fx.shop).await?, 2);
    assert_eq!(used(&fx.shop, &fx.branch, &period).await?, Some(30));
    Ok(())
}

#[laravel::test]
async fn full_storefront_swaps_the_form_for_a_wa_button_and_rejecting_restores_the_slot(
    app: Application,
) -> laravel::Result<()> {
    let fx = shop_fixture("kuota-online", "KON", Plan::Gratis).await?;
    let service = deep_clean(&fx.shop).await?;
    let period = this_month(&fx.shop);
    set_used(&fx.shop, &fx.branch, &period, 29).await?;

    app.get("/pesan")
        .header("host", shop_host(&fx.shop))
        .await
        .assert_ok()
        .assert_see("action=\"/pesan\"");
    online_order(&app, &fx, &service).await.assert_redirect();
    assert_eq!(used(&fx.shop, &fx.branch, &period).await?, Some(30));

    app.get("/pesan")
        .header("host", shop_host(&fx.shop))
        .await
        .assert_ok()
        .assert_see("Order online sedang penuh bulan ini")
        .assert_see("Chat toko di WhatsApp")
        .assert_dont_see("action=\"/pesan\"");
    online_order(&app, &fx, &service)
        .await
        .assert_redirect_back_with_errors(&["picks"]);
    assert_eq!(order_count(&fx.shop).await?, 1);

    let waiting = Order::query()
        .filter(Order::shop_id.eq(fx.shop.id))
        .first_or_fail()
        .await?;
    app.post(format!("/order/{}/tolak", waiting.id))
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form([("reason", "Penuh")])
        .await
        .assert_redirect();
    assert_eq!(used(&fx.shop, &fx.branch, &period).await?, Some(29));
    app.get("/pesan")
        .header("host", shop_host(&fx.shop))
        .await
        .assert_see("action=\"/pesan\"");
    Ok(())
}

#[laravel::test]
async fn pro_orders_are_counted_but_never_limited(app: Application) -> laravel::Result<()> {
    let fx = shop_fixture("kuota-pro", "KPR", Plan::Pro).await?;
    let service = deep_clean(&fx.shop).await?;
    let period = this_month(&fx.shop);
    set_used(&fx.shop, &fx.branch, &period, 30).await?;

    staff_order(&app, &fx, &service).await.assert_redirect();
    online_order(&app, &fx, &service).await.assert_redirect();
    assert_eq!(order_count(&fx.shop).await?, 2);
    assert_eq!(used(&fx.shop, &fx.branch, &period).await?, Some(32));

    app.get("/")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_ok()
        .assert_dont_see("order bulan ini");
    app.get("/")
        .header("host", shop_host(&fx.shop))
        .await
        .assert_ok()
        .assert_dont_see("Dibuat dengan");
    Ok(())
}

#[laravel::test]
async fn dashboard_warns_the_owner_from_the_24th_order(app: Application) -> laravel::Result<()> {
    let fx = shop_fixture("kuota-warn", "KWR", Plan::Gratis).await?;
    let period = this_month(&fx.shop);
    set_used(&fx.shop, &fx.branch, &period, 23).await?;

    app.get("/")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_ok()
        .assert_dont_see("order bulan ini");

    db::table("usage_counters")
        .filter(col("shop_id").eq(fx.shop.id))
        .update(values! { n: 24 })
        .await?;
    app.get("/")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_ok()
        .assert_see("24 dari 30 order bulan ini sudah terpakai")
        .assert_see("Lihat paket Pro");

    db::table("usage_counters")
        .filter(col("shop_id").eq(fx.shop.id))
        .update(values! { n: 30 })
        .await?;
    app.get("/")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_see("Batas 30 order bulan ini sudah tercapai");
    app.get("/")
        .header("host", shop_host(&fx.shop))
        .await
        .assert_ok()
        .assert_see("Dibuat dengan");
    Ok(())
}

#[laravel::test]
async fn quota_follows_the_shop_month_and_refunds_the_month_of_the_order(app: Application) -> laravel::Result<()> {
    let fx = shop_fixture("kuota-bulan", "KBL", Plan::Gratis).await?;
    let service = deep_clean(&fx.shop).await?;

    // 30 Nov 17:30 UTC is already 1 Dec 00:30 in Jakarta.
    app.travel_to("2026-11-30T17:30:00Z".parse::<Timestamp>().unwrap());
    staff_order(&app, &fx, &service).await.assert_redirect();
    assert_eq!(used(&fx.shop, &fx.branch, "2026-12").await?, Some(1));
    assert_eq!(used(&fx.shop, &fx.branch, "2026-11").await?, None);
    let order = Order::query()
        .filter(Order::shop_id.eq(fx.shop.id))
        .first_or_fail()
        .await?;

    // Cancelled in January: December gets its slot back, January is untouched.
    app.travel_to("2027-01-03T03:00:00Z".parse::<Timestamp>().unwrap());
    app.post(format!("/order/{}/status", order.id))
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form([("status", "batal")])
        .await
        .assert_redirect();
    assert_eq!(used(&fx.shop, &fx.branch, "2026-12").await?, Some(0));
    assert_eq!(used(&fx.shop, &fx.branch, "2027-01").await?, None);
    Ok(())
}

#[laravel::test]
async fn limit_starts_the_month_after_pro_ends(app: Application) -> laravel::Result<()> {
    let mut fx = shop_fixture("kuota-grace", "KGR", Plan::Gratis).await?;
    app.travel_to("2026-12-20T05:00:00Z".parse::<Timestamp>().unwrap());
    let now: Timestamp = laravel::now().into();

    assert!(quota::quota_applies(&fx.shop, now));

    // Pro ended on 10 Dec: December stays unlimited.
    update!(fx.shop { pro_until: Some("2026-12-10T05:00:00Z".parse::<Timestamp>().unwrap()) }).await?;
    assert!(!quota::quota_applies(&fx.shop, now));

    // Pro ended in November: the limit is back in December.
    update!(fx.shop { pro_until: Some("2026-11-28T05:00:00Z".parse::<Timestamp>().unwrap()) }).await?;
    assert!(quota::quota_applies(&fx.shop, now));
    Ok(())
}

#[laravel::test]
async fn quota_is_isolated_between_tenants(app: Application) -> laravel::Result<()> {
    let a = shop_fixture("kuota-a", "KQA", Plan::Gratis).await?;
    let b = shop_fixture("kuota-b", "KQB", Plan::Gratis).await?;
    let service_a = deep_clean(&a.shop).await?;
    let period = this_month(&b.shop);
    set_used(&b.shop, &b.branch, &period, 30).await?;
    let (b_waiting, _) = order_with_pairs(&b, &b.branch, "KQB-AAAAA1", OrderStatus::MenungguKonfirmasi, 1).await?;
    let (b_active, _) = order_with_pairs(&b, &b.branch, "KQB-AAAAA2", OrderStatus::Diterima, 1).await?;

    // A full shop B does not block shop A.
    staff_order(&app, &a, &service_a).await.assert_redirect();
    assert_eq!(used(&a.shop, &a.branch, &period).await?, Some(1));

    // Owner A cannot reject or cancel B's orders, and B's counter is untouched.
    app.post(format!("/order/{}/tolak", b_waiting.id))
        .header("host", APP_HOST)
        .acting_as(&a.owner)
        .form([("reason", "x")])
        .await
        .assert_not_found();
    app.post(format!("/order/{}/status", b_active.id))
        .header("host", APP_HOST)
        .acting_as(&a.owner)
        .form([("status", "batal")])
        .await
        .assert_not_found();
    assert_eq!(used(&b.shop, &b.branch, &period).await?, Some(30));
    assert_eq!(Order::find_or_fail(b_active.id).await?.status, OrderStatus::Diterima);
    Ok(())
}
