use app::models::{Branch, Service, Shop, User};
use laravel::testing::prelude::*;

#[laravel::test]
async fn onboarding_steps_1_to_3_validate_and_activate_shop_subdomain(app: Application) -> laravel::Result<()> {
    let unverified = User::factory().unverified().create().await?;
    app.get("/mulai")
        .acting_as(&unverified)
        .await
        .assert_redirect_to("/verifikasi-email");

    let owner = User::factory().create().await?;

    // Reserved slug, light color (< 4.5:1 contrast), and invalid WA are rejected
    app.post("/mulai")
        .acting_as(&owner)
        .from("/mulai")
        .form([
            ("name", "Toko Baru"),
            ("slug", "admin"),
            ("accent_color", "#eeeeee"),
            ("branch_name", "Cabang Utama"),
            ("whatsapp", "12345"),
        ])
        .await
        .assert_redirect_back_with_errors(&["slug", "accent_color", "whatsapp"]);

    // Valid step 1 creates shop, branch, and owner membership
    let step1_res = app
        .post("/mulai")
        .acting_as(&owner)
        .from("/mulai")
        .form([
            ("name", "Sepatu Bersih"),
            ("slug", "sepatu-bersih"),
            ("accent_color", "#16423c"),
            ("branch_name", "Cabang Kemuning"),
            ("address", "Jl. Kemuning No. 12"),
            ("whatsapp", "0812 3456 7890"),
        ])
        .await;
    step1_res.assert_redirect_to("/mulai/jam");

    let shop = Shop::first_where(Shop::slug.eq("sepatu-bersih"))
        .await?
        .expect("shop should exist");
    assert_eq!(shop.accent_color, "#16423c");
    assert_eq!(shop.order_prefix, "SPT");

    let branch = Branch::first_where(Branch::shop_id.eq(shop.id))
        .await?
        .expect("first branch should exist");
    assert_eq!(branch.name, "Cabang Kemuning");
    assert_eq!(branch.whatsapp.as_deref(), Some("6281234567890"));

    // Step 2 rejects close <= open and invalid timezone
    app.post("/mulai/jam")
        .acting_as(&owner)
        .with_cookies_from(&step1_res)
        .from("/mulai/jam")
        .form([
            ("timezone", "Invalid/Zone"),
            ("open_mon", "1"),
            ("from_mon", "18:00"),
            ("to_mon", "09:00"),
        ])
        .await
        .assert_redirect_back_with_errors(&["timezone", "mon"]);

    // Valid step 2 saves opening hours & timezone
    let step2_res = app
        .post("/mulai/jam")
        .acting_as(&owner)
        .with_cookies_from(&step1_res)
        .from("/mulai/jam")
        .form([
            ("timezone", "Asia/Makassar"),
            ("open_mon", "1"),
            ("from_mon", "09:00"),
            ("to_mon", "18:00"),
            ("open_tue", "1"),
            ("from_tue", "09:00"),
            ("to_tue", "18:00"),
        ])
        .await;
    step2_res.assert_redirect_to("/mulai/layanan");

    let updated_shop = Shop::find_or_fail(shop.id).await?;
    assert_eq!(updated_shop.timezone, "Asia/Makassar");
    assert!(updated_shop.opening_hours.is_some());

    // Step 3 saves initial services
    let step3_res = app
        .post("/mulai/layanan")
        .acting_as(&owner)
        .with_cookies_from(&step2_res)
        .from("/mulai/layanan")
        .form([
            ("services[0][name]", "Regular Clean"),
            ("services[0][price]", "30000"),
            ("services[0][est_days]", "3"),
            ("services[1][name]", "Deep Clean"),
            ("services[1][price]", "40000"),
            ("services[1][est_days]", "4"),
        ])
        .await;
    step3_res.assert_redirect();

    let services = Service::query()
        .filter(Service::shop_id.eq(shop.id))
        .order_by(Service::sort_order.asc())
        .get()
        .await?;
    assert_eq!(services.len(), 2);
    assert_eq!(services[0].name, "Regular Clean");
    assert_eq!(services[1].price, 40_000);

    // Subdomain storefront is live immediately with shop, hours, and services
    app.get("http://sepatu-bersih.localhost:8000/")
        .await
        .assert_ok()
        .assert_view_is("shop.show")
        .assert_see("Sepatu Bersih")
        .assert_see("Jl. Kemuning No. 12")
        .assert_see("Regular Clean")
        .assert_see("Deep Clean")
        .assert_see_html("--brand: #16423c;");

    Ok(())
}
