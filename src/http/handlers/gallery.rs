use laravel::auth::Authenticated;
use laravel::head::{self, Head, Robots};
use laravel::http::UploadedFile;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use laravel::view::View;

use crate::http::handlers::dashboard;
use crate::http::handlers::services::ReorderForm;
use crate::models::{GalleryPhoto, GalleryPhotoPolicy, User};
use crate::services::uploads::{self, UploadKind};
use crate::support::tenant::ShopScope;

#[laravel::input]
#[validate(authenticated)]
pub struct StoreGalleryForm {
    #[validate(
        required.message("Pilih foto sebelum."),
        image.message("Foto sebelum harus berupa gambar."),
        max_kilobytes(5120).message("Ukuran gambar maksimal 5 MB.")
    )]
    pub before: UploadedFile,
    #[validate(
        required.message("Pilih foto sesudah."),
        image.message("Foto sesudah harus berupa gambar."),
        max_kilobytes(5120).message("Ukuran gambar maksimal 5 MB.")
    )]
    pub after: UploadedFile,
    #[validate(max_length(120).message("Keterangan maksimal 120 karakter."))]
    pub caption: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateGalleryForm {
    #[validate(
        image.message("Foto sebelum harus berupa gambar."),
        max_kilobytes(5120).message("Ukuran gambar maksimal 5 MB.")
    )]
    pub before: Option<UploadedFile>,
    #[validate(
        image.message("Foto sesudah harus berupa gambar."),
        max_kilobytes(5120).message("Ukuran gambar maksimal 5 MB.")
    )]
    pub after: Option<UploadedFile>,
    #[validate(max_length(120).message("Keterangan maksimal 120 karakter."))]
    pub caption: Option<String>,
}

pub async fn index(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_owner(&user, session).await?;
    dashboard::share_chrome(&request, &user, &scope, "gallery").await?;
    head::merge(Head::new().title("Galeri before-after").robots(Robots::None));

    let items = GalleryPhoto::for_shop(&scope)
        .order_by(GalleryPhoto::sort_order.asc())
        .order_by(GalleryPhoto::id.asc())
        .get()
        .await?;

    Ok(view("dashboard.gallery.index", data! { items }))
}

pub async fn create_form(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_owner(&user, session).await?;
    dashboard::share_chrome(&request, &user, &scope, "gallery").await?;
    head::merge(Head::new().title("Tambah before-after").robots(Robots::None));

    Ok(view(
        "dashboard.gallery.form",
        data! { item => Option::<GalleryPhoto>::None },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<StoreGalleryForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;

    let before_key = match uploads::save_uploaded_file(UploadKind::Gallery, &form.before).await? {
        Ok(key) => key,
        Err(err) => invalid!(before => err.to_string()),
    };

    let after_key = match uploads::save_uploaded_file(UploadKind::Gallery, &form.after).await? {
        Ok(key) => key,
        Err(err) => {
            uploads::delete_image(Some(&before_key)).await?;
            invalid!(after => err.to_string());
        }
    };

    let next_order = GalleryPhoto::for_shop(&scope)
        .order_by(GalleryPhoto::sort_order.desc())
        .value(GalleryPhoto::sort_order)
        .await?
        .unwrap_or(-1)
        + 1;

    create!(GalleryPhoto {
        shop: &scope.shop,
        before_photo: before_key,
        after_photo: after_key,
        caption: form.caption,
        sort_order: next_order,
    })
    .await?;

    Ok(redirect!(index).with("status", "Foto before-after ditambahkan."))
}

pub async fn edit(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    request: Request,
) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_owner(&user, session).await?;
    let item = GalleryPhoto::for_shop(&scope)
        .filter(GalleryPhoto::id.eq(id))
        .first_or_fail()
        .await?;
    user.authorize(GalleryPhotoPolicy::manage, &item).await?;

    dashboard::share_chrome(&request, &user, &scope, "gallery").await?;
    head::merge(Head::new().title("Edit before-after").robots(Robots::None));

    Ok(view("dashboard.gallery.form", data! { item => Some(item) }))
}

pub async fn update_item(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
    Valid(form): Valid<UpdateGalleryForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    let mut item = GalleryPhoto::for_shop(&scope)
        .filter(GalleryPhoto::id.eq(id))
        .first_or_fail()
        .await?;
    user.authorize(GalleryPhotoPolicy::manage, &item).await?;

    let new_before = if let Some(ref file) = form.before {
        match uploads::save_uploaded_file(UploadKind::Gallery, file).await? {
            Ok(key) => Some(key),
            Err(err) => invalid!(before => err.to_string()),
        }
    } else {
        None
    };

    let new_after = if let Some(ref file) = form.after {
        match uploads::save_uploaded_file(UploadKind::Gallery, file).await? {
            Ok(key) => Some(key),
            Err(err) => {
                uploads::delete_image(new_before.as_deref()).await?;
                invalid!(after => err.to_string());
            }
        }
    } else {
        None
    };

    let old_before = item.before_photo.clone();
    let old_after = item.after_photo.clone();
    let target_before = new_before.clone().unwrap_or_else(|| old_before.clone());
    let target_after = new_after.clone().unwrap_or_else(|| old_after.clone());

    update!(item {
        before_photo: target_before,
        after_photo: target_after,
        caption: form.caption,
    })
    .await?;

    if new_before.is_some() {
        uploads::delete_image(Some(&old_before)).await?;
    }
    if new_after.is_some() {
        uploads::delete_image(Some(&old_after)).await?;
    }

    Ok(redirect!(index).with("status", "Galeri before-after disimpan."))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    let item = GalleryPhoto::for_shop(&scope)
        .filter(GalleryPhoto::id.eq(id))
        .first_or_fail()
        .await?;
    user.authorize(GalleryPhotoPolicy::manage, &item).await?;

    let before = item.before_photo.clone();
    let after = item.after_photo.clone();
    item.delete().await?;
    uploads::delete_image(Some(&before)).await?;
    uploads::delete_image(Some(&after)).await?;

    Ok(redirect!(index).with("status", "Item galeri dihapus."))
}

pub async fn reorder(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
    Valid(form): Valid<ReorderForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    let rows = GalleryPhoto::for_shop(&scope)
        .order_by(GalleryPhoto::sort_order.asc())
        .order_by(GalleryPhoto::id.asc())
        .get()
        .await?;

    let Some(pos) = rows.iter().position(|g| g.id == id) else {
        return Err(laravel::abort(404));
    };

    let swap_idx = if form.dir == "up" && pos > 0 {
        pos - 1
    } else if form.dir == "down" && pos + 1 < rows.len() {
        pos + 1
    } else {
        return Ok(redirect!(index));
    };

    let mut ordered_ids: Vec<u64> = rows.iter().map(|g| g.id).collect();
    ordered_ids.swap(pos, swap_idx);

    for (idx, row_id) in ordered_ids.into_iter().enumerate() {
        GalleryPhoto::for_shop(&scope)
            .filter(GalleryPhoto::id.eq(row_id))
            .update()
            .sort_order(idx as i32)
            .await?;
    }

    Ok(redirect!(index))
}
