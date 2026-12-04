use crate::actions::audit;
use laravel::auth::Authenticated;
use laravel::head::{self, Head, Robots};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::view::View;

use crate::http::handlers::dashboard;
use crate::http::handlers::services::ReorderForm;
use crate::models::{PickupZone, PickupZonePolicy, User};
use crate::support::tenant::ShopScope;

#[laravel::input]
#[validate(authenticated)]
pub struct ZoneForm {
    #[validate(
        required.message("Isi nama zona."),
        min_length(2).message("Nama zona 2–60 karakter."),
        max_length(60).message("Nama zona 2–60 karakter.")
    )]
    pub name: String,
    #[validate(
        required.message("Isi ongkir pickup."),
        min_value(0).message("Ongkir minimal Rp0."),
        max_value(1_000_000).message("Ongkir maksimal Rp1.000.000.")
    )]
    pub fee: i32,
    #[serde(default)]
    pub active: bool,
}

pub async fn index(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_owner(&user, session).await?;
    dashboard::share_chrome(&request, &user, &scope, "zones").await?;
    head::merge(Head::new().title("Zona pickup").robots(Robots::None));

    let zones = PickupZone::for_shop(&scope)
        .order_by(PickupZone::sort_order.asc())
        .order_by(PickupZone::id.asc())
        .get()
        .await?;

    Ok(view("dashboard.zones.index", data! { zones }))
}

pub async fn create_form(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_owner(&user, session).await?;
    dashboard::share_chrome(&request, &user, &scope, "zones").await?;
    head::merge(Head::new().title("Tambah zona pickup").robots(Robots::None));

    Ok(view(
        "dashboard.zones.form",
        data! { zone => Option::<PickupZone>::None },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<ZoneForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;

    let next_order = PickupZone::for_shop(&scope)
        .order_by(PickupZone::sort_order.desc())
        .value(PickupZone::sort_order)
        .await?
        .unwrap_or(-1)
        + 1;

    let created = create!(PickupZone {
        shop: &scope.shop,
        name: form.name,
        fee: form.fee,
        active: form.active,
        sort_order: next_order,
    })
    .await?;
    audit::record(
        &scope,
        "zone.create",
        "pickup_zone",
        created.id,
        Some(serde_json::json!({ "name": created.name, "fee": created.fee })),
    )
    .await?;

    Ok(redirect!(index).with("status", "Zona pickup ditambahkan."))
}

pub async fn edit(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    request: Request,
) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_owner(&user, session).await?;
    let zone = PickupZone::for_shop(&scope)
        .filter(PickupZone::id.eq(id))
        .first_or_fail()
        .await?;
    user.authorize(PickupZonePolicy::manage, &zone).await?;

    dashboard::share_chrome(&request, &user, &scope, "zones").await?;
    head::merge(Head::new().title("Edit zona pickup").robots(Robots::None));

    Ok(view("dashboard.zones.form", data! { zone => Some(zone) }))
}

pub async fn update_zone(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
    Valid(form): Valid<ZoneForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    let mut zone = PickupZone::for_shop(&scope)
        .filter(PickupZone::id.eq(id))
        .first_or_fail()
        .await?;
    user.authorize(PickupZonePolicy::manage, &zone).await?;

    update!(zone {
        name: form.name,
        fee: form.fee,
        active: form.active,
    })
    .await?;
    audit::record(
        &scope,
        "zone.update",
        "pickup_zone",
        zone.id,
        Some(serde_json::json!({ "name": zone.name, "fee": zone.fee })),
    )
    .await?;

    Ok(redirect!(index).with("status", "Zona pickup disimpan."))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    let zone = PickupZone::for_shop(&scope)
        .filter(PickupZone::id.eq(id))
        .first_or_fail()
        .await?;
    user.authorize(PickupZonePolicy::manage, &zone).await?;

    let (zone_id, name) = (zone.id, zone.name.clone());
    zone.delete().await?;
    audit::record(
        &scope,
        "zone.delete",
        "pickup_zone",
        zone_id,
        Some(serde_json::json!({ "name": name })),
    )
    .await?;

    Ok(redirect!(index).with("status", "Zona pickup dihapus."))
}

pub async fn reorder(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
    Valid(form): Valid<ReorderForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    let rows = PickupZone::for_shop(&scope)
        .order_by(PickupZone::sort_order.asc())
        .order_by(PickupZone::id.asc())
        .get()
        .await?;

    let Some(pos) = rows.iter().position(|z| z.id == id) else {
        return Err(laravel::abort(404));
    };

    let swap_idx = if form.dir == "up" && pos > 0 {
        pos - 1
    } else if form.dir == "down" && pos + 1 < rows.len() {
        pos + 1
    } else {
        return Ok(redirect!(index));
    };

    let mut ordered_ids: Vec<u64> = rows.iter().map(|z| z.id).collect();
    ordered_ids.swap(pos, swap_idx);

    for (idx, row_id) in ordered_ids.into_iter().enumerate() {
        PickupZone::for_shop(&scope)
            .filter(PickupZone::id.eq(row_id))
            .update()
            .sort_order(idx as i32)
            .await?;
    }

    Ok(redirect!(index))
}
