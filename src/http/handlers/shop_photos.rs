use laravel::auth::Authenticated;
use laravel::db;
use laravel::head::{self, Head, Robots};
use laravel::http::UploadedFile;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use laravel::view::View;

use crate::http::handlers::dashboard;
use crate::http::handlers::services::ReorderForm;
use crate::models::{MAX_SHOP_PHOTOS, ShopPhoto, ShopPhotoPolicy, User};
use crate::services::uploads::{self, UploadKind};
use crate::support::tenant::ShopScope;

#[laravel::input]
#[validate(authenticated)]
pub struct StoreShopPhotoForm {
    #[validate(
        required.message("Pilih foto terlebih dahulu."),
        image.message("File harus berupa gambar (JPG, PNG, GIF, atau WebP)."),
        max_kilobytes(5120).message("Ukuran gambar maksimal 5 MB.")
    )]
    pub photo: UploadedFile,
    #[validate(max_length(120).message("Keterangan maksimal 120 karakter."))]
    pub caption: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateShopPhotoForm {
    #[validate(
        image.message("File harus berupa gambar (JPG, PNG, GIF, atau WebP)."),
        max_kilobytes(5120).message("Ukuran gambar maksimal 5 MB.")
    )]
    pub photo: Option<UploadedFile>,
    #[validate(max_length(120).message("Keterangan maksimal 120 karakter."))]
    pub caption: Option<String>,
}

pub async fn index(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_owner(&user, session).await?;
    dashboard::share_chrome(&request, &user, &scope, "shop_photos").await?;
    head::merge(Head::new().title("Foto toko").robots(Robots::None));

    let photos = ShopPhoto::for_shop(&scope)
        .order_by(ShopPhoto::sort_order.asc())
        .order_by(ShopPhoto::id.asc())
        .get()
        .await?;

    Ok(view(
        "dashboard.shop_photos.index",
        data! {
            photos,
            max_photos => MAX_SHOP_PHOTOS,
        },
    ))
}

pub async fn create_form(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_owner(&user, session).await?;
    dashboard::share_chrome(&request, &user, &scope, "shop_photos").await?;
    head::merge(Head::new().title("Tambah foto toko").robots(Robots::None));

    let count = ShopPhoto::for_shop(&scope).count().await?;

    Ok(view(
        "dashboard.shop_photos.form",
        data! {
            item => Option::<ShopPhoto>::None,
            at_limit => count >= MAX_SHOP_PHOTOS,
            max_photos => MAX_SHOP_PHOTOS,
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<StoreShopPhotoForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;

    let existing_count = ShopPhoto::for_shop(&scope).count().await?;
    if existing_count >= MAX_SHOP_PHOTOS {
        invalid!(photo => format!("Maksimal {MAX_SHOP_PHOTOS} foto toko."));
    }

    let photo_key = match uploads::save_uploaded_file(UploadKind::Gallery, &form.photo).await? {
        Ok(key) => key,
        Err(err) => invalid!(photo => err.to_string()),
    };

    let inserted = db::transaction(async |_| {
        let current = ShopPhoto::for_shop(&scope)
            .order_by(ShopPhoto::sort_order.asc())
            .order_by(ShopPhoto::id.asc())
            .lock_for_update()
            .get()
            .await?;

        if current.len() as u64 >= MAX_SHOP_PHOTOS {
            return Ok(false);
        }

        let next_order = current.last().map_or(0, |p| p.sort_order + 1);
        create!(ShopPhoto {
            shop: &scope.shop,
            photo: photo_key.clone(),
            caption: form.caption.clone(),
            sort_order: next_order,
        })
        .await?;

        Ok(true)
    })
    .await?;

    if !inserted {
        uploads::delete_image(Some(&photo_key)).await?;
        invalid!(photo => format!("Maksimal {MAX_SHOP_PHOTOS} foto toko."));
    }

    Ok(redirect!(index).with("status", "Foto toko ditambahkan."))
}

pub async fn edit(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    request: Request,
) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_owner(&user, session).await?;
    let item = ShopPhoto::for_shop(&scope)
        .filter(ShopPhoto::id.eq(id))
        .first_or_fail()
        .await?;
    user.authorize(ShopPhotoPolicy::manage, &item).await?;

    dashboard::share_chrome(&request, &user, &scope, "shop_photos").await?;
    head::merge(Head::new().title("Edit foto toko").robots(Robots::None));

    Ok(view(
        "dashboard.shop_photos.form",
        data! {
            item => Some(item),
            at_limit => false,
            max_photos => MAX_SHOP_PHOTOS,
        },
    ))
}

pub async fn update_photo(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
    Valid(form): Valid<UpdateShopPhotoForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    let mut item = ShopPhoto::for_shop(&scope)
        .filter(ShopPhoto::id.eq(id))
        .first_or_fail()
        .await?;
    user.authorize(ShopPhotoPolicy::manage, &item).await?;

    let new_photo = if let Some(ref file) = form.photo {
        match uploads::save_uploaded_file(UploadKind::Gallery, file).await? {
            Ok(key) => Some(key),
            Err(err) => invalid!(photo => err.to_string()),
        }
    } else {
        None
    };

    let old_photo = item.photo.clone();
    let target_photo = new_photo.clone().unwrap_or_else(|| old_photo.clone());

    update!(item {
        photo: target_photo,
        caption: form.caption,
    })
    .await?;

    if new_photo.is_some() {
        uploads::delete_image(Some(&old_photo)).await?;
    }

    Ok(redirect!(index).with("status", "Foto toko diperbarui."))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    let item = ShopPhoto::for_shop(&scope)
        .filter(ShopPhoto::id.eq(id))
        .first_or_fail()
        .await?;
    user.authorize(ShopPhotoPolicy::manage, &item).await?;

    let photo = item.photo.clone();
    item.delete().await?;
    uploads::delete_image(Some(&photo)).await?;

    Ok(redirect!(index).with("status", "Foto toko dihapus."))
}

pub async fn reorder(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
    Valid(form): Valid<ReorderForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    let rows = ShopPhoto::for_shop(&scope)
        .order_by(ShopPhoto::sort_order.asc())
        .order_by(ShopPhoto::id.asc())
        .get()
        .await?;

    let Some(pos) = rows.iter().position(|p| p.id == id) else {
        return Err(laravel::abort(404));
    };

    let swap_idx = if form.dir == "up" && pos > 0 {
        pos - 1
    } else if form.dir == "down" && pos + 1 < rows.len() {
        pos + 1
    } else {
        return Ok(redirect!(index));
    };

    let mut ordered_ids: Vec<u64> = rows.iter().map(|p| p.id).collect();
    ordered_ids.swap(pos, swap_idx);

    for (idx, row_id) in ordered_ids.into_iter().enumerate() {
        ShopPhoto::for_shop(&scope)
            .filter(ShopPhoto::id.eq(row_id))
            .update()
            .sort_order(idx as i32)
            .await?;
    }

    Ok(redirect!(index))
}
