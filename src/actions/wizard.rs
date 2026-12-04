use laravel::db;
use laravel::model::{create, update};

use crate::actions::audit;
use crate::models::{Branch, OpeningHours, Service, Shop, ShopMember, ShopRole, User};
use crate::support::shop_rules::prefix_from_name;
use crate::support::tenant::ShopScope;

pub struct CreateShopInput {
    pub name: String,
    pub slug: String,
    pub accent_color: String,
    pub branch_name: String,
    pub address: Option<String>,
    pub whatsapp: String,
}

#[derive(Debug, thiserror::Error)]
#[error("slug is already taken")]
pub struct SlugTakenError;

/// Wizard step 1: create shop, first branch, and owner membership atomically.
pub async fn create_shop(
    owner: &User,
    input: CreateShopInput,
) -> laravel::Result<Result<(Shop, Branch), SlugTakenError>> {
    let prefix = prefix_from_name(&input.name);

    let result = db::transaction(async |_| {
        let shop = create!(Shop {
            name: &input.name,
            slug: &input.slug,
            accent_color: &input.accent_color,
            order_prefix: &prefix,
        })
        .await?;

        let branch = create!(Branch {
            shop: &shop,
            name: &input.branch_name,
            address: input.address.clone(),
            whatsapp: Some(input.whatsapp.clone()),
        })
        .await?;

        create!(ShopMember {
            shop: &shop,
            user: owner,
            role: ShopRole::Owner,
        })
        .await?;

        Ok((shop, branch))
    })
    .await;

    match result {
        Ok(pair) => Ok(Ok(pair)),
        Err(err) if db::is_unique_violation(&err) => Ok(Err(SlugTakenError)),
        Err(err) => Err(err),
    }
}

pub async fn save_opening_hours(
    scope: &ShopScope,
    opening_hours: OpeningHours,
    timezone: &str,
) -> laravel::Result<Shop> {
    scope.require_owner()?;

    let mut shop = scope.shop.clone();
    update!(shop {
        opening_hours,
        timezone,
    })
    .await?;

    audit::record(
        scope,
        "settings.update",
        "shop",
        scope.shop_id,
        Some(serde_json::json!({ "fields": ["opening_hours", "timezone"] })),
    )
    .await?;

    Ok(shop)
}

pub struct ServiceDraft {
    pub name: String,
    pub price: i32,
    pub est_days: i32,
}

pub async fn sync_services(scope: &ShopScope, rows: Vec<ServiceDraft>) -> laravel::Result<Vec<Service>> {
    scope.require_owner()?;

    db::transaction(async |_| {
        Service::for_shop(scope).delete().await?;

        let mut saved = Vec::with_capacity(rows.len());
        for (index, row) in rows.into_iter().enumerate() {
            let service = create!(Service {
                shop: &scope.shop,
                name: row.name,
                price: row.price,
                est_days: row.est_days,
                sort_order: index as i32,
            })
            .await?;
            saved.push(service);
        }

        Ok(saved)
    })
    .await
}

pub async fn save_qris(scope: &ShopScope, qris_static: &str) -> laravel::Result<Shop> {
    scope.require_owner()?;

    let mut shop = scope.shop.clone();
    update!(shop { qris_static }).await?;

    audit::record(
        scope,
        "settings.update",
        "shop",
        scope.shop_id,
        Some(serde_json::json!({ "fields": ["qris_static"] })),
    )
    .await?;

    Ok(shop)
}

pub async fn save_maps(scope: &ShopScope, google_place_id: &str, maps_url: Option<&str>) -> laravel::Result<Shop> {
    scope.require_owner()?;

    let mut shop = scope.shop.clone();
    if let Some(url) = maps_url {
        update!(shop {
            google_place_id,
            maps_url: url,
        })
        .await?;
    } else {
        update!(shop { google_place_id }).await?;
    }

    audit::record(
        scope,
        "settings.update",
        "shop",
        scope.shop_id,
        Some(serde_json::json!({ "fields": ["maps_url", "google_place_id"] })),
    )
    .await?;

    Ok(shop)
}
