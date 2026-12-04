use app::models::{Branch, PickupZone, Shop, ShopMember, ShopRole, StatusStage, User};
use app::support::order_status::{OrderStatus, bulk_status_options, load_shop_stages, next_stage_for, status_options};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn create_owner_shop(slug: &str, name: &str) -> laravel::Result<(User, Shop)> {
    let user = User::factory().create().await?;
    let shop = create!(Shop {
        slug,
        name,
        accent_color: "#16423c",
        timezone: "Asia/Jakarta",
        order_prefix: "ZNS",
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
async fn owner_can_crud_pickup_zones_with_cross_tenant_isolation(app: Application) -> laravel::Result<()> {
    let (owner_a, shop_a) = create_owner_shop("zona-a", "Zona A").await?;
    let (owner_b, _) = create_owner_shop("zona-b", "Zona B").await?;

    app.post("/zona")
        .header("host", "app.localhost:8000")
        .acting_as(&owner_a)
        .form([("name", "Banjarbaru Kota"), ("fee", "10000"), ("active", "on")])
        .await
        .assert_redirect_to("/zona");

    let zone = PickupZone::query()
        .filter(PickupZone::shop_id.eq(shop_a.id))
        .first_or_fail()
        .await?;
    assert_eq!(zone.name, "Banjarbaru Kota");
    assert_eq!(zone.fee, 10_000);
    assert!(zone.active);

    // Cross-tenant access returns 404.
    app.get(format!("/zona/{}", zone.id))
        .header("host", "app.localhost:8000")
        .acting_as(&owner_b)
        .await
        .assert_not_found();

    // Update fee and deactivate.
    app.post(format!("/zona/{}", zone.id))
        .header("host", "app.localhost:8000")
        .acting_as(&owner_a)
        .form([("name", "Banjarbaru Kota"), ("fee", "15000")])
        .await
        .assert_redirect_to("/zona");

    let reloaded = PickupZone::find_or_fail(zone.id).await?;
    assert_eq!(reloaded.fee, 15_000);
    assert!(!reloaded.active);
    assert_eq!(PickupZone::active_for_shop(shop_a.id).count().await?, 0);

    // Delete zone.
    app.post(format!("/zona/{}/hapus", zone.id))
        .header("host", "app.localhost:8000")
        .acting_as(&owner_a)
        .await
        .assert_redirect_to("/zona");
    assert!(PickupZone::find(zone.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn disabled_middle_stages_are_hidden_from_status_transitions(app: Application) -> laravel::Result<()> {
    let (owner, shop) = create_owner_shop("tahap-a", "Tahap A").await?;

    // Rename "dicuci" to "Disikat", disable "dikeringkan", keep "qc" active with default label.
    app.post("/tahap")
        .header("host", "app.localhost:8000")
        .acting_as(&owner)
        .form([
            ("label_dicuci", "Disikat"),
            ("active_dicuci", "on"),
            ("label_dikeringkan", "Dikeringkan"),
            ("label_qc", ""),
            ("active_qc", "on"),
        ])
        .await
        .assert_redirect_to("/tahap");

    let stages = load_shop_stages(shop.id).await?;
    let dicuci = stages.iter().find(|s| s.key == OrderStatus::Dicuci).unwrap();
    assert_eq!(dicuci.label, "Disikat");
    assert!(dicuci.active);

    let dikeringkan = stages.iter().find(|s| s.key == OrderStatus::Dikeringkan).unwrap();
    assert!(!dikeringkan.active);

    // Transition options must exclude disabled stage "dikeringkan".
    let opts = status_options(&stages, OrderStatus::Diterima);
    assert!(
        opts.iter()
            .any(|s| s.key == OrderStatus::Dicuci && s.label == "Disikat")
    );
    assert!(!opts.iter().any(|s| s.key == OrderStatus::Dikeringkan));
    assert!(opts.iter().any(|s| s.key == OrderStatus::Qc));

    let bulk_opts = bulk_status_options(&stages);
    assert!(!bulk_opts.iter().any(|s| s.key == OrderStatus::Dikeringkan));

    // Next sequential stage from "dicuci" skips disabled "dikeringkan" and lands on "qc".
    let next = next_stage_for(&stages, OrderStatus::Dicuci, false).unwrap();
    assert_eq!(next.key, OrderStatus::Qc);

    // Persisted overrides exist in DB.
    assert_eq!(
        StatusStage::query()
            .filter(StatusStage::shop_id.eq(shop.id))
            .count()
            .await?,
        3
    );

    Ok(())
}
