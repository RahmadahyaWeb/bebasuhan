use app::models::{Branch, Shop, ShopMember, User};
use app::support::tenant::ShopScope;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn user_in_shop_a_gets_404_when_reading_or_mutating_shop_b_branch(app: Application) -> laravel::Result<()> {
    let owner_a = User::factory().create().await?;
    let owner_b = User::factory().create().await?;

    let shop_a = Shop::factory().create().await?;
    let shop_b = Shop::factory().create().await?;

    create!(ShopMember {
        shop: &shop_a,
        user: &owner_a,
        role: app::models::ShopRole::Owner
    })
    .await?;
    create!(ShopMember {
        shop: &shop_b,
        user: &owner_b,
        role: app::models::ShopRole::Owner
    })
    .await?;

    let branch_a = create!(Branch::factory() { shop: &shop_a, name: "Cabang A" }).await?;
    let branch_b = create!(Branch::factory() { shop: &shop_b, name: "Cabang B" }).await?;

    // Unauthenticated API/JSON request is rejected with 401
    app.get(format!("/branches/{}", branch_b.id))
        .header("accept", "application/json")
        .await
        .assert_unauthorized();

    // Unauthenticated browser request is redirected to /masuk
    app.get(format!("/branches/{}", branch_b.id))
        .await
        .assert_redirect_to("/masuk");

    // Shop A owner can list only Shop A's branches and read/update Shop A's branch
    app.get("/branches")
        .acting_as(&owner_a)
        .await
        .assert_ok()
        .assert_json_count(1)
        .assert_json_path("0.id", branch_a.id);

    app.get(format!("/branches/{}", branch_a.id))
        .acting_as(&owner_a)
        .await
        .assert_ok()
        .assert_json_path("name", "Cabang A");

    // Cross-tenant read returns 404 (not 403) so Shop B's existence is never leaked
    app.get(format!("/branches/{}", branch_b.id))
        .acting_as(&owner_a)
        .await
        .assert_not_found();

    // Cross-tenant mutation returns 404 and leaves Shop B's record untouched
    app.patch(format!("/branches/{}", branch_b.id))
        .acting_as(&owner_a)
        .json(json!({ "name": "Hacked Branch" }))
        .await
        .assert_not_found();

    let reloaded_b = Branch::find_or_fail(branch_b.id).await?;
    assert_eq!(reloaded_b.name, "Cabang B");

    // ShopScope::for_user rejects foreign shop_id with 404
    let err = ShopScope::for_user(&owner_a, shop_b.id).await.unwrap_err();
    assert_eq!(err.status(), 404);

    Ok(())
}

#[laravel::test]
async fn staff_can_view_their_branch_but_cannot_mutate_it(app: Application) -> laravel::Result<()> {
    let staff = User::factory().create().await?;
    let shop = Shop::factory().pro().create().await?;
    let branch = create!(Branch::factory() { shop: &shop, name: "Cabang Utama" }).await?;
    let other_branch = create!(Branch::factory() { shop: &shop, name: "Cabang Lain" }).await?;

    create!(ShopMember {
        shop: &shop,
        user: &staff,
        role: app::models::ShopRole::Staf,
        branch: &branch,
    })
    .await?;

    app.get(format!("/branches/{}", branch.id))
        .acting_as(&staff)
        .await
        .assert_ok();

    // Branch-locked staff gets 404 for another branch in the same shop
    app.get(format!("/branches/{}", other_branch.id))
        .acting_as(&staff)
        .await
        .assert_not_found();

    // Staff cannot mutate branches (403)
    app.patch(format!("/branches/{}", branch.id))
        .acting_as(&staff)
        .json(json!({ "name": "Renamed" }))
        .await
        .assert_forbidden();

    Ok(())
}
