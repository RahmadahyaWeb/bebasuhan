use laravel::db::seeder;
use laravel::model::{create, update};

use crate::models::{Branch, OpeningHours, Plan, Service, Shop, ShopMember, ShopRole, User};

const SOKLENN_ADDRESS: &str = "Jl. Ambulung, Kemuning, Kec. Banjarbaru Selatan, Kota Banjar Baru, Kalimantan Selatan";
const SOKLENN_DESCRIPTION: &str = "Cuci sepatu di Banjarbaru. Regular Clean sampai Deep Clean, dikerjakan tangan satu per satu. Bisa antar sendiri atau dijemput.";

/// Seed Soklenn (Banjarbaru, WITA) idempotently for local development and tests.
#[seeder(without_events)]
pub async fn soklenn() -> laravel::Result<()> {
    let mut shop = Shop::first_or_create(
        Shop::slug.eq("soklenn"),
        create!(Shop {
            name: "Soklenn",
            accent_color: "#16423c",
            timezone: "Asia/Makassar",
            order_prefix: "SKL",
            plan: Plan::Pro,
            ..
        }),
    )
    .await?;

    if shop.description.is_none() || shop.opening_hours.is_none() {
        let description = shop
            .description
            .clone()
            .unwrap_or_else(|| SOKLENN_DESCRIPTION.to_owned());
        let instagram = shop.instagram.clone().unwrap_or_else(|| "soklenn.store".to_owned());
        let tiktok = shop.tiktok.clone().unwrap_or_else(|| "soklenn.store".to_owned());
        let opening_hours = shop.opening_hours.clone().unwrap_or_else(OpeningHours::default_daily);

        update!(shop {
            description,
            instagram,
            tiktok,
            opening_hours,
        })
        .await?;
    }

    let existing_branch = Branch::first_where(Branch::shop_id.eq(shop.id)).await?;
    if existing_branch.is_none() {
        create!(Branch {
            shop: &shop,
            name: "Soklenn Banjarbaru",
            address: Some(SOKLENN_ADDRESS.to_owned()),
            whatsapp: Some("6281234567890".to_owned()),
        })
        .await?;
    }

    let owner = User::first_or_create(
        User::email.eq("owner@soklenn.test"),
        create!(User {
            name: "Owner Soklenn",
            email_verified_at: laravel::now(),
            password: "password",
            ..
        }),
    )
    .await?;

    ShopMember::first_or_create(
        ShopMember::shop_id.eq(shop.id) & ShopMember::user_id.eq(owner.id),
        create!(ShopMember {
            role: ShopRole::Owner,
            ..
        }),
    )
    .await?;

    let has_services = Service::query().filter(Service::shop_id.eq(shop.id)).exists().await?;
    if !has_services {
        create!([
            Service {
                shop: &shop,
                name: "Regular Clean",
                price: 30_000,
                est_days: 4,
                sort_order: 0,
            },
            Service {
                shop: &shop,
                name: "Deep Clean",
                price: 40_000,
                est_days: 4,
                sort_order: 1,
            },
        ])
        .await?;
    }

    Ok(())
}
