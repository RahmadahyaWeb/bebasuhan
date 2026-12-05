mod support;

use app::models::{Order, OrderItem, PayStatus, Plan, Service, WaMessage, WaMessageKind, WarrantyClaim};
use app::support::order_rules::ItemServiceSnapshot;
use app::support::order_status::OrderStatus;
use laravel::db::{self, Json, col};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use support::{APP_HOST, ShopFixture, order_with_pairs, shop_fixture, shop_host};

async fn warranty_shop(slug: &str, prefix: &str, plan: Plan) -> laravel::Result<ShopFixture> {
    let mut fx = shop_fixture(slug, prefix, plan).await?;
    update!(fx.shop { warranty_days: 7, owner_wa_phone: Some("6281299990000".to_owned()) }).await?;
    Ok(fx)
}

async fn finished_order(fx: &ShopFixture, code: &str) -> laravel::Result<Order> {
    let (mut order, _) = order_with_pairs(fx, &fx.branch, code, OrderStatus::Selesai, 2).await?;
    let now: Timestamp = laravel::now().into();
    update!(order {
        completed_at: Some(now)
    })
    .await?;
    Ok(order)
}

fn claim(app: &Application, fx: &ShopFixture, token: &str, reason: &str) -> laravel::testing::TestRequest {
    app.post(format!("/t/{token}/garansi"))
        .header("host", shop_host(&fx.shop))
        .form([("reason", reason.to_owned())])
}

#[laravel::test]
async fn claim_creates_linked_rp0_order_and_notifies_owner(app: Application) -> laravel::Result<()> {
    let fx = warranty_shop("garansi-ok", "GRS", Plan::Pro).await?;
    let source = finished_order(&fx, "GRS-AAAAA1").await?;

    app.get(format!("/t/{}", source.track_token))
        .header("host", shop_host(&fx.shop))
        .await
        .assert_ok()
        .assert_see("Garansi cuci (7 hari)")
        .assert_see("Klaim garansi")
        .assert_see("Cuci lagi");

    claim(&app, &fx, &source.track_token, "Sol kiri masih kuning")
        .await
        .assert_redirect_to(format!("/t/{}#garansi", source.track_token));

    let claim_row = WarrantyClaim::query()
        .filter(WarrantyClaim::shop_id.eq(fx.shop.id))
        .first_or_fail()
        .await?;
    let warranty = Order::find_or_fail(claim_row.warranty_order_id).await?;
    assert_eq!(warranty.parent_order_id, Some(source.id));
    assert_eq!(warranty.total, 0);
    // Warranty orders never take a monthly quota slot.
    let counted: Option<i32> = db::table("usage_counters")
        .filter(col("shop_id").eq(fx.shop.id))
        .value("n")
        .await?;
    assert_eq!(counted, None);
    assert_eq!(warranty.pay_status, PayStatus::Lunas);
    assert_eq!(warranty.status, OrderStatus::MenungguKonfirmasi);
    assert_eq!(warranty.price_note.as_deref(), Some("Garansi dari GRS-AAAAA1"));
    let items = OrderItem::query()
        .filter(OrderItem::order_id.eq(warranty.id))
        .get()
        .await?;
    assert_eq!(items.len(), 2);
    assert!(
        items
            .iter()
            .all(|i| i.price == 0 && i.services.0[0].name.ends_with("(Garansi)"))
    );
    assert!(
        WaMessage::query()
            .filter(WaMessage::order_id.eq(warranty.id) & WaMessage::kind.eq(WaMessageKind::OwnerNotice))
            .exists()
            .await?
    );

    // A warranty order cannot be claimed again.
    let mut w = warranty.clone();
    update!(w {
        status: OrderStatus::Selesai,
        completed_at: Some(Timestamp::from(laravel::now()))
    })
    .await?;
    claim(&app, &fx, &w.track_token, "Masih kotor lagi")
        .await
        .assert_invalid(&["reason"]);

    // Dashboard: staff sees the claim but not the owner-only settings shortcut.
    app.get("/garansi")
        .header("host", APP_HOST)
        .acting_as(&fx.staff)
        .await
        .assert_ok()
        .assert_see(&warranty.code)
        .assert_see("Sol kiri masih kuning")
        .assert_dont_see("Atur masa garansi");
    app.get("/garansi")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_ok()
        .assert_see("Atur masa garansi");
    Ok(())
}

#[laravel::test]
async fn expired_unfinished_and_free_claims_are_rejected(app: Application) -> laravel::Result<()> {
    let fx = warranty_shop("garansi-exp", "GRE", Plan::Pro).await?;
    let source = finished_order(&fx, "GRE-AAAAA1").await?;
    let (open, _) = order_with_pairs(&fx, &fx.branch, "GRE-AAAAA2", OrderStatus::Dicuci, 1).await?;

    claim(&app, &fx, &open.track_token, "Belum selesai tapi kotor")
        .await
        .assert_invalid(&["reason"]);
    claim(&app, &fx, &source.track_token, "abc")
        .await
        .assert_invalid(&["reason"]);

    app.travel(8.days());
    claim(&app, &fx, &source.track_token, "Sol kiri masih kuning")
        .await
        .assert_invalid(&["reason"]);
    app.get(format!("/t/{}", source.track_token))
        .header("host", shop_host(&fx.shop))
        .await
        .assert_ok()
        .assert_dont_see("Kirim klaim garansi");

    let free = warranty_shop("garansi-free", "GRF", Plan::Gratis).await?;
    let free_order = finished_order(&free, "GRF-AAAAA1").await?;
    claim(&app, &free, &free_order.track_token, "Sol kiri masih kuning")
        .await
        .assert_invalid(&["reason"]);
    assert_eq!(WarrantyClaim::query().count().await?, 0);
    Ok(())
}

#[laravel::test]
async fn reorder_prefills_active_services_for_pro_only(app: Application) -> laravel::Result<()> {
    let fx = warranty_shop("ulang-pro", "ULP", Plan::Pro).await?;
    let service = create!(Service {
        shop: &fx.shop,
        name: "Fast Clean",
        price: 35_000,
        est_days: 1,
        sort_order: 0
    })
    .await?;
    let source = finished_order(&fx, "ULP-AAAAA1").await?;
    let mut items = OrderItem::query()
        .filter(OrderItem::order_id.eq(source.id))
        .get()
        .await?;
    let snapshot = ItemServiceSnapshot {
        service_id: service.id,
        name: service.name.clone(),
        price: 35_000,
        est_days: 1,
    };
    update!(items[0] { services: Json(vec![snapshot]) }).await?;

    app.get(format!("/pesan?ulang={}", source.track_token))
        .header("host", shop_host(&fx.shop))
        .await
        .assert_ok()
        .assert_see("Diisi dari order ULP-AAAAA1")
        .assert_see("(1 layanan lama sudah tidak tersedia.)")
        .assert_see("value=\"Rina\"");

    let free = warranty_shop("ulang-free", "ULF", Plan::Gratis).await?;
    create!(Service {
        shop: &free.shop,
        name: "Fast Clean",
        price: 35_000,
        est_days: 1,
        sort_order: 0
    })
    .await?;
    let free_order = finished_order(&free, "ULF-AAAAA1").await?;
    app.get(format!("/pesan?ulang={}", free_order.track_token))
        .header("host", shop_host(&free.shop))
        .await
        .assert_ok()
        .assert_dont_see("Diisi dari order");
    app.get(format!("/t/{}", free_order.track_token))
        .header("host", shop_host(&free.shop))
        .await
        .assert_dont_see("Cuci lagi");
    Ok(())
}
