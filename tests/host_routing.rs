use app::models::{Shop, ShopMember, ShopRole, User};
use app::seeders;
use app::support::host::{RESERVED_SLUGS, Site, site_from_host};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
fn host_parser_routes_all_domains_and_rejects_reserved_slugs() {
    let root = "janjiyan.web.id";

    assert_eq!(site_from_host(Some("janjiyan.web.id"), root, false), Site::Landing);
    assert_eq!(site_from_host(Some("www.janjiyan.web.id"), root, false), Site::Landing);
    assert_eq!(site_from_host(Some("app.janjiyan.web.id"), root, false), Site::App);
    assert_eq!(site_from_host(Some("admin.janjiyan.web.id"), root, false), Site::Admin);
    assert_eq!(
        site_from_host(Some("soklenn.janjiyan.web.id"), root, false),
        Site::Shop {
            slug: "soklenn".to_owned()
        }
    );

    // Local dev hosts
    assert_eq!(site_from_host(Some("localhost:8000"), root, true), Site::App);
    assert_eq!(site_from_host(Some("www.localhost:8000"), root, true), Site::Landing);
    assert_eq!(site_from_host(Some("app.localhost:8000"), root, true), Site::App);
    assert_eq!(site_from_host(Some("admin.localhost:8000"), root, true), Site::Admin);
    assert_eq!(
        site_from_host(Some("soklenn.localhost:8000"), root, true),
        Site::Shop {
            slug: "soklenn".to_owned()
        }
    );

    // nip.io hosts (dashed and dotted)
    assert_eq!(
        site_from_host(Some("192-168-1-5.nip.io:8000"), root, true),
        Site::Landing
    );
    assert_eq!(
        site_from_host(Some("app.192-168-1-5.nip.io:8000"), root, true),
        Site::App
    );
    assert_eq!(
        site_from_host(Some("admin.192-168-1-5.nip.io:8000"), root, true),
        Site::Admin
    );
    assert_eq!(
        site_from_host(Some("soklenn.192-168-1-5.nip.io:8000"), root, true),
        Site::Shop {
            slug: "soklenn".to_owned()
        }
    );
    assert_eq!(
        site_from_host(Some("soklenn.127.0.0.1.nip.io:8000"), root, true),
        Site::Shop {
            slug: "soklenn".to_owned()
        }
    );

    // Reserved slugs can never resolve as shop
    for reserved in RESERVED_SLUGS {
        if *reserved != "app" && *reserved != "admin" && *reserved != "www" {
            assert_eq!(
                site_from_host(Some(&format!("{reserved}.janjiyan.web.id")), root, true),
                Site::None
            );
            assert_eq!(
                site_from_host(Some(&format!("{reserved}.localhost:8000")), root, true),
                Site::None
            );
        }
    }
}

#[laravel::test]
async fn all_four_host_modes_render_and_unknown_or_reserved_slugs_return_404(app: Application) -> laravel::Result<()> {
    app.seed(seeders::soklenn).await;

    // 1. Landing: janjiyan.web.id, www.janjiyan.web.id, www.localhost:8000, nip.io root
    app.get("http://janjiyan.web.id/")
        .await
        .assert_ok()
        .assert_view_is("landing.index")
        .assert_see("Satu link rapi untuk toko cuci sepatu kamu.");

    app.get("http://www.localhost:8000/")
        .await
        .assert_ok()
        .assert_view_is("landing.index");

    app.get("http://192-168-1-5.nip.io:8000/")
        .await
        .assert_ok()
        .assert_view_is("landing.index");

    let owner = User::factory().create().await?;
    let soklenn = Shop::first_where(Shop::slug.eq("soklenn")).await?.unwrap();
    create!(ShopMember {
        shop: &soklenn,
        user: &owner,
        role: ShopRole::Owner
    })
    .await?;
    let admin = User::factory().admin().create().await?;

    // 2. App dashboard: guests redirect to /masuk; authenticated users see dashboard
    app.get("http://localhost:8000/").await.assert_redirect_to("/masuk");

    app.get("http://app.janjiyan.web.id/")
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_view_is("dashboard.index");

    app.get("http://localhost:8000/")
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_view_is("dashboard.index");

    app.get("http://app.192-168-1-5.nip.io:8000/")
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_view_is("dashboard.index");

    // 3. Admin: guests redirect to /masuk; non-admin gets 403; admin sees panel
    app.get("http://admin.localhost:8000/")
        .await
        .assert_redirect_to("/masuk");

    app.get("http://admin.localhost:8000/")
        .acting_as(&owner)
        .await
        .assert_forbidden();

    app.get("http://admin.janjiyan.web.id/")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_view_is("admin.index")
        .assert_see("Panel Pengelola Platform");

    app.get("http://admin.localhost:8000/")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_view_is("admin.index");

    // 4. Shop storefront: soklenn.janjiyan.web.id, soklenn.localhost:8000, soklenn.192-168-1-5.nip.io
    app.get("http://soklenn.janjiyan.web.id/")
        .await
        .assert_ok()
        .assert_view_is("shop.show")
        .assert_see("Soklenn")
        .assert_see_html("--brand: #16423c;");

    app.get("http://soklenn.localhost:8000/")
        .await
        .assert_ok()
        .assert_view_is("shop.show")
        .assert_see("Soklenn Banjarbaru");

    app.get("http://soklenn.192-168-1-5.nip.io:8000/")
        .await
        .assert_ok()
        .assert_view_is("shop.show")
        .assert_see("Soklenn");

    // Unknown slug returns 404
    app.get("http://toko-tidak-ada.localhost:8000/")
        .await
        .assert_not_found();

    // Reserved non-site subdomains return 404
    for reserved in ["api", "t", "r"] {
        app.get(format!("http://{reserved}.localhost:8000/"))
            .await
            .assert_not_found();
    }

    // Tracking route only exists on shop host, and rejects unknown tokens with 404
    app.get("http://soklenn.localhost:8000/t/abcdefghijklmnopqrstuv")
        .await
        .assert_not_found();
    app.get("http://app.localhost:8000/t/abcdefghijklmnopqrstuv")
        .await
        .assert_not_found();

    // Suspended shop returns 404 on public storefront
    let suspended = Shop::factory().suspended().create().await?;
    app.get(format!("http://{}.localhost:8000/", suspended.slug))
        .await
        .assert_not_found();

    Ok(())
}
