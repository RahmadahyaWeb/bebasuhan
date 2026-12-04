use laravel::auth::Authenticated;
use laravel::head::{self, Head, Robots};
use laravel::http::UploadedFile;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;
use laravel::view::View;

use crate::actions::audit;
use crate::http::handlers::dashboard;
use crate::models::{Branch, User};
use crate::services::uploads::{self, UploadKind};
use crate::support::shop_rules::{accent_error, clean_social_handle, is_valid_order_prefix, normalize_whatsapp};
use crate::support::tenant::ShopScope;

#[laravel::input]
#[validate(authenticated)]
pub struct ProfileForm {
    #[validate(
        required.message("Isi nama toko."),
        min_length(2).message("Nama toko 2–100 karakter."),
        max_length(100).message("Nama toko 2–100 karakter.")
    )]
    pub name: String,
    #[validate(max_length(500).message("Deskripsi maksimal 500 karakter."))]
    pub description: Option<String>,
    #[transform(lowercase)]
    #[validate(required.message("Pilih warna toko."))]
    pub accent_color: String,
    #[transform(uppercase)]
    #[validate(required.message("Isi awalan kode order."))]
    pub order_prefix: String,
    #[validate(max_length(500).message("Alamat terlalu panjang."))]
    pub address: Option<String>,
    #[validate(required.message("Isi nomor WA toko."))]
    pub whatsapp: String,
    pub instagram: Option<String>,
    pub tiktok: Option<String>,
    #[validate(
        image.message("Logo harus berupa gambar."),
        max_kilobytes(5120).message("Ukuran logo maksimal 5 MB.")
    )]
    pub logo: Option<UploadedFile>,
    #[validate(
        image.message("Banner harus berupa gambar."),
        max_kilobytes(5120).message("Ukuran banner maksimal 5 MB.")
    )]
    pub banner: Option<UploadedFile>,
    #[serde(default)]
    pub remove_logo: bool,
    #[serde(default)]
    pub remove_banner: bool,
}

pub async fn edit(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_owner(&user, session).await?;
    dashboard::share_chrome(&request, &user, &scope, "profile").await?;
    head::merge(Head::new().title("Profil & banner toko").robots(Robots::None));

    let primary_branch = Branch::for_shop(&scope).order_by(Branch::id.asc()).first().await?;

    Ok(view(
        "dashboard.profile.edit",
        data! {
            shop => scope.shop,
            branch => primary_branch,
        },
    ))
}

pub async fn update_profile(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<ProfileForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;

    if let Some(msg) = accent_error(&form.accent_color) {
        invalid!(accent_color => msg);
    }

    if !is_valid_order_prefix(&form.order_prefix) {
        invalid!(order_prefix => "Pakai 2–5 huruf kapital, misal SKL.");
    }

    let Some(wa) = normalize_whatsapp(&form.whatsapp) else {
        invalid!(whatsapp => "Isi nomor WA toko yang valid, misal 0812 3456 7890.");
    };

    let instagram = match form.instagram.as_deref() {
        Some(raw) if !raw.trim().is_empty() => match clean_social_handle(raw) {
            Some(handle) => Some(handle),
            None => invalid!(instagram => "Tulis nama akun Instagram saja, misal soklenn.store."),
        },
        _ => None,
    };

    let tiktok = match form.tiktok.as_deref() {
        Some(raw) if !raw.trim().is_empty() => match clean_social_handle(raw) {
            Some(handle) => Some(handle),
            None => invalid!(tiktok => "Tulis nama akun TikTok saja, misal soklenn.store."),
        },
        _ => None,
    };

    let new_logo = if let Some(ref file) = form.logo {
        match uploads::save_uploaded_file(UploadKind::Logo, file).await? {
            Ok(key) => Some(Some(key)),
            Err(err) => invalid!(logo => err.to_string()),
        }
    } else if form.remove_logo {
        Some(None)
    } else {
        None
    };

    let new_banner = if let Some(ref file) = form.banner {
        match uploads::save_uploaded_file(UploadKind::Banner, file).await? {
            Ok(key) => Some(Some(key)),
            Err(err) => {
                if let Some(Some(ref key)) = new_logo {
                    uploads::delete_image(Some(key)).await?;
                }
                invalid!(banner => err.to_string());
            }
        }
    } else if form.remove_banner {
        Some(None)
    } else {
        None
    };

    let mut shop = scope.shop.clone();
    let old_logo = shop.logo.clone();
    let old_banner = shop.banner.clone();

    let target_logo = match &new_logo {
        Some(val) => val.clone(),
        None => old_logo.clone(),
    };
    let target_banner = match &new_banner {
        Some(val) => val.clone(),
        None => old_banner.clone(),
    };

    let mut changed_fields: Vec<&'static str> = Vec::new();
    if shop.name != form.name {
        changed_fields.push("name");
    }
    if shop.description != form.description {
        changed_fields.push("description");
    }
    if shop.accent_color != form.accent_color {
        changed_fields.push("accent_color");
    }
    if shop.order_prefix != form.order_prefix {
        changed_fields.push("order_prefix");
    }
    if shop.instagram != instagram {
        changed_fields.push("instagram");
    }
    if shop.tiktok != tiktok {
        changed_fields.push("tiktok");
    }
    if new_logo.is_some() {
        changed_fields.push("logo");
    }
    if new_banner.is_some() {
        changed_fields.push("banner");
    }

    update!(shop {
        name: form.name,
        description: form.description,
        accent_color: form.accent_color,
        order_prefix: form.order_prefix,
        instagram,
        tiktok,
        logo: target_logo,
        banner: target_banner,
    })
    .await?;

    if new_logo.is_some() {
        uploads::delete_image(old_logo.as_deref()).await?;
    }
    if new_banner.is_some() {
        uploads::delete_image(old_banner.as_deref()).await?;
    }

    if let Some(mut branch) = Branch::for_shop(&scope).order_by(Branch::id.asc()).first().await? {
        if branch.address != form.address {
            changed_fields.push("address");
        }
        if branch.whatsapp.as_deref() != Some(wa.as_str()) {
            changed_fields.push("whatsapp");
        }
        update!(branch {
            address: form.address,
            whatsapp: Some(wa),
        })
        .await?;
    }

    if !changed_fields.is_empty() {
        audit::record(
            &scope,
            "settings.update",
            "shop",
            scope.shop_id,
            Some(serde_json::json!({ "fields": changed_fields })),
        )
        .await?;
    }

    Ok(redirect!(edit).with("status", "Profil toko tersimpan."))
}
