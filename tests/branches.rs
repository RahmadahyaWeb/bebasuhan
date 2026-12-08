mod support;

use app::models::{AuditLog, Branch, Plan, ShopMember};
use app::support::order_status::OrderStatus;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::json;
use support::{APP_HOST, order_with_pairs, shop_fixture};

#[laravel::test]
async fn owner_manages_branches_with_free_limit_and_delete_guards(app: Application) -> laravel::Result<()> {
    let free = shop_fixture("cabang-free", "CBF", Plan::Gratis).await?;
    app.post("/cabang")
        .header("host", APP_HOST)
        .acting_as(&free.owner)
        .form([("name", "Cabang Dua")])
        .await
        .assert_redirect_to("/cabang");
    assert_eq!(
        Branch::query().filter(Branch::shop_id.eq(free.shop.id)).count().await?,
        1
    );

    let fx = shop_fixture("cabang-pro", "CBP", Plan::Pro).await?;
    app.post("/cabang")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form([("name", "X")])
        .await
        .assert_invalid(&["name"]);
    app.post("/cabang")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form([("name", "Cabang B"), ("whatsapp", "123")])
        .await
        .assert_invalid(&["whatsapp"]);
    app.post("/cabang")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form([("name", "Cabang B"), ("whatsapp", "0812 2222 3333")])
        .await
        .assert_redirect_to("/cabang");
    let b = Branch::query()
        .filter(Branch::shop_id.eq(fx.shop.id) & Branch::name.eq("Cabang B"))
        .first_or_fail()
        .await?;
    assert_eq!(b.whatsapp.as_deref(), Some("6281222223333"));

    app.post(format!("/cabang/{}", b.id))
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form([("name", "Cabang Banjar")])
        .await
        .assert_redirect_to("/cabang");
    order_with_pairs(&fx, &fx.branch, "CBP-AAAAA1", OrderStatus::Dicuci, 1).await?;
    app.post(format!("/cabang/{}/hapus", fx.branch.id))
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_redirect_to("/cabang");
    assert!(Branch::find(fx.branch.id).await?.is_some());
    app.post(format!("/cabang/{}/hapus", b.id))
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_redirect_to("/cabang");
    assert!(Branch::find(b.id).await?.is_none());
    assert!(
        AuditLog::query()
            .filter(AuditLog::action.eq("branch.delete"))
            .exists()
            .await?
    );

    // Foreign shop branch -> 404, staff -> 403.
    app.post(format!("/cabang/{}", free.branch.id))
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form([("name", "Curian")])
        .await
        .assert_not_found();
    app.get("/cabang")
        .header("host", APP_HOST)
        .acting_as(&fx.staff)
        .await
        .assert_redirect_to("/");
    Ok(())
}

#[laravel::test]
async fn branch_a_orders_do_not_leak_into_branch_b_filter(app: Application) -> laravel::Result<()> {
    let fx = shop_fixture("cabang-iso", "CBI", Plan::Pro).await?;
    let branch_b = create!(Branch {
        shop: &fx.shop,
        name: "Cabang B"
    })
    .await?;
    let (order_a, _) = order_with_pairs(&fx, &fx.branch, "CBI-AAAAA1", OrderStatus::Dicuci, 1).await?;
    let (order_b, _) = order_with_pairs(&fx, &branch_b, "CBI-BBBBB1", OrderStatus::Dicuci, 1).await?;

    // Owner: all branches, then only B.
    app.get("/order")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_ok()
        .assert_see(&order_a.code)
        .assert_see(&order_b.code)
        .assert_see("Semua cabang (2)");
    app.post("/cabang/aktif")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form([("branch_id", branch_b.id.to_string())])
        .await
        .assert_redirect()
        .assert_session_has("active_branch_id", json!(branch_b.id));
    let pick_b = json!({ "active_branch_id": branch_b.id });
    app.get("/order")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .with_session(pick_b.clone())
        .await
        .assert_ok()
        .assert_see(&order_b.code)
        .assert_dont_see(&order_a.code);
    app.get("/")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .with_session(pick_b.clone())
        .await
        .assert_ok()
        .assert_dont_see(&order_a.code);
    // Deep links still open (switcher filters lists only).
    app.get(format!("/order/{}", order_a.id))
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .with_session(pick_b.clone())
        .await
        .assert_ok();
    // Back to all.
    app.post("/cabang/aktif")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .with_session(pick_b.clone())
        .form([("branch_id", "")])
        .await
        .assert_redirect()
        .assert_session_missing("active_branch_id");

    // Staff locked to A: never sees B, cannot switch, B detail is 404.
    let mut member = ShopMember::query()
        .filter(ShopMember::user_id.eq(fx.staff.id))
        .first_or_fail()
        .await?;
    update!(member {
        branch_id: Some(fx.branch.id)
    })
    .await?;
    app.get("/order")
        .header("host", APP_HOST)
        .acting_as(&fx.staff)
        .with_session(pick_b.clone())
        .await
        .assert_ok()
        .assert_see(&order_a.code)
        .assert_dont_see(&order_b.code);
    app.get(format!("/order/{}", order_b.id))
        .header("host", APP_HOST)
        .acting_as(&fx.staff)
        .await
        .assert_not_found();
    app.get("/scan?code=CBI-BBBBB1")
        .header("host", APP_HOST)
        .acting_as(&fx.staff)
        .await
        .assert_see("tidak ditemukan di toko ini");

    // A foreign branch id cannot be picked.
    let other = shop_fixture("cabang-iso-x", "CBX", Plan::Pro).await?;
    app.post("/cabang/aktif")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form([("branch_id", other.branch.id.to_string())])
        .await
        .assert_not_found();
    Ok(())
}
