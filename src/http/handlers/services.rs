use crate::actions::audit;
use laravel::auth::Authenticated;
use laravel::head::{self, Head, Robots};
use laravel::http::UploadedFile;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use laravel::view::View;

use crate::http::handlers::dashboard;
use crate::models::{Service, ServicePolicy, User};
use crate::services::uploads::{self, UploadKind};
use crate::support::tenant::ShopScope;

#[laravel::input]
#[validate(authenticated)]
pub struct ServiceForm {
    #[validate(
        required.message("Isi nama layanan."),
        min_length(2).message("Nama layanan 2–100 karakter."),
        max_length(100).message("Nama layanan 2–100 karakter.")
    )]
    pub name: String,
    #[validate(
        required.message("Isi harga layanan."),
        min_value(0).message("Harga minimal Rp0."),
        max_value(10_000_000).message("Harga maksimal Rp10.000.000.")
    )]
    pub price: i32,
    #[validate(
        required.message("Isi estimasi hari."),
        min_value(0).message("Estimasi 0–60 hari."),
        max_value(60).message("Estimasi 0–60 hari.")
    )]
    pub est_days: i32,
    #[validate(
        image.message("File harus berupa gambar (JPG, PNG, GIF, atau WebP)."),
        max_kilobytes(5120).message("Ukuran gambar maksimal 5 MB.")
    )]
    pub photo: Option<UploadedFile>,
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub remove_photo: bool,
}

#[laravel::input]
#[validate(authenticated)]
pub struct ReorderForm {
    #[validate(required, one_of("up", "down"))]
    pub dir: String,
}

pub async fn index(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_owner(&user, session).await?;
    dashboard::share_chrome(&request, &user, &scope, "services").await?;
    head::merge(Head::new().title("Layanan & harga").robots(Robots::None));

    let services = Service::for_shop(&scope)
        .order_by(Service::sort_order.asc())
        .order_by(Service::id.asc())
        .get()
        .await?;

    Ok(view("dashboard.services.index", data! { services }))
}

pub async fn create_form(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_owner(&user, session).await?;
    dashboard::share_chrome(&request, &user, &scope, "services").await?;
    head::merge(Head::new().title("Tambah layanan").robots(Robots::None));

    Ok(view(
        "dashboard.services.form",
        data! { service => Option::<Service>::None },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<ServiceForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;

    let photo = if let Some(ref file) = form.photo {
        match uploads::save_uploaded_file(UploadKind::Service, file).await? {
            Ok(key) => Some(key),
            Err(err) => invalid!(photo => err.to_string()),
        }
    } else {
        None
    };

    let next_order = Service::for_shop(&scope)
        .order_by(Service::sort_order.desc())
        .value(Service::sort_order)
        .await?
        .unwrap_or(-1)
        + 1;

    let created = create!(Service {
        shop: &scope.shop,
        name: form.name,
        price: form.price,
        est_days: form.est_days,
        photo,
        active: form.active,
        sort_order: next_order,
    })
    .await?;
    audit::record(
        &scope,
        "service.create",
        "service",
        created.id,
        Some(serde_json::json!({ "name": created.name, "price": created.price })),
    )
    .await?;

    Ok(redirect!(index).with("status", "Layanan berhasil ditambahkan."))
}

pub async fn edit(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    request: Request,
) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_owner(&user, session).await?;
    let service = Service::for_shop(&scope)
        .filter(Service::id.eq(id))
        .first_or_fail()
        .await?;
    user.authorize(ServicePolicy::manage, &service).await?;

    dashboard::share_chrome(&request, &user, &scope, "services").await?;
    head::merge(Head::new().title("Edit layanan").robots(Robots::None));

    Ok(view("dashboard.services.form", data! { service => Some(service) }))
}

pub async fn update_service(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
    Valid(form): Valid<ServiceForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    let mut service = Service::for_shop(&scope)
        .filter(Service::id.eq(id))
        .first_or_fail()
        .await?;
    user.authorize(ServicePolicy::manage, &service).await?;

    let old_photo = service.photo.clone();
    let new_photo = if let Some(ref file) = form.photo {
        match uploads::save_uploaded_file(UploadKind::Service, file).await? {
            Ok(key) => Some(Some(key)),
            Err(err) => invalid!(photo => err.to_string()),
        }
    } else if form.remove_photo {
        Some(None)
    } else {
        None
    };

    let target_photo = match &new_photo {
        Some(val) => val.clone(),
        None => old_photo.clone(),
    };

    update!(service {
        name: form.name,
        price: form.price,
        est_days: form.est_days,
        active: form.active,
        photo: target_photo,
    })
    .await?;

    if new_photo.is_some() {
        uploads::delete_image(old_photo.as_deref()).await?;
    }
    audit::record(
        &scope,
        "service.update",
        "service",
        service.id,
        Some(serde_json::json!({ "name": service.name, "price": service.price })),
    )
    .await?;

    Ok(redirect!(index).with("status", "Layanan berhasil disimpan."))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    let service = Service::for_shop(&scope)
        .filter(Service::id.eq(id))
        .first_or_fail()
        .await?;
    user.authorize(ServicePolicy::manage, &service).await?;

    let photo = service.photo.clone();
    let (service_id, name) = (service.id, service.name.clone());
    service.delete().await?;
    audit::record(
        &scope,
        "service.delete",
        "service",
        service_id,
        Some(serde_json::json!({ "name": name })),
    )
    .await?;
    uploads::delete_image(photo.as_deref()).await?;

    Ok(redirect!(index).with("status", "Layanan dihapus."))
}

pub async fn reorder(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
    Valid(form): Valid<ReorderForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    let rows = Service::for_shop(&scope)
        .order_by(Service::sort_order.asc())
        .order_by(Service::id.asc())
        .get()
        .await?;

    let Some(pos) = rows.iter().position(|s| s.id == id) else {
        return Err(laravel::abort(404));
    };

    let swap_idx = if form.dir == "up" && pos > 0 {
        pos - 1
    } else if form.dir == "down" && pos + 1 < rows.len() {
        pos + 1
    } else {
        return Ok(redirect!(index));
    };

    let mut ordered_ids: Vec<u64> = rows.iter().map(|s| s.id).collect();
    ordered_ids.swap(pos, swap_idx);

    for (idx, row_id) in ordered_ids.into_iter().enumerate() {
        Service::for_shop(&scope)
            .filter(Service::id.eq(row_id))
            .update()
            .sort_order(idx as i32)
            .await?;
    }

    Ok(redirect!(index))
}
