use laravel::auth::Authenticated;
use laravel::head::{self, Head, Robots};
use laravel::http::UploadedFile;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;
use laravel::view::View;

use crate::actions::audit;
use crate::http::handlers::dashboard;
use crate::models::{Branch, MAX_WARRANTY_DAYS, User};
use crate::services::uploads::{self, UploadKind};
use crate::support::shop_rules::{accent_error, clean_social_handle, is_valid_order_prefix, normalize_whatsapp};
use crate::support::tenant::ShopScope;

#[laravel::input]
#[validate(authenticated)]
pub struct ProfileForm {
    pub name: Option<String>,
    #[validate(max_length(500).message("Maksimal 500 karakter."))]
    pub description: Option<String>,
    #[transform(lowercase)]
    pub accent_color: Option<String>,
    #[transform(uppercase)]
    #[validate(required.message("Pakai 2–5 huruf, misal SKL."))]
    pub order_prefix: String,
    #[validate(max_length(500).message("Alamat terlalu panjang."))]
    pub address: Option<String>,
    #[validate(required.message("Isi nomor WA toko, misal 0812 3456 7890."))]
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
    pub warranty_days: Option<String>,
    pub pickup_reminder_days: Option<String>,
    pub storage_fee_start_days: Option<String>,
    pub storage_fee_per_day: Option<String>,
}

struct ProSettings {
    warranty_days: i32,
    pickup_reminder_days: Option<i32>,
    storage_fee_start_days: Option<i32>,
    storage_fee_per_day: i32,
}

fn parse_day_count(raw: Option<&str>, max: i32) -> Result<Option<i32>, ()> {
    match raw.map(str::trim).filter(|v| !v.is_empty()) {
        None => Ok(None),
        Some(v) => match v.parse::<i32>() {
            Ok(n) if (1..=max).contains(&n) => Ok(Some(n)),
            _ => Err(()),
        },
    }
}

fn parse_pro_settings(form: &ProfileForm) -> laravel::Result<ProSettings> {
    let warranty_days = match form.warranty_days.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        None => 0,
        Some(v) => match v.parse::<i32>() {
            Ok(n) if (0..=MAX_WARRANTY_DAYS).contains(&n) => n,
            _ => invalid!(warranty_days => "Isi angka 0 sampai 90 hari (0 = nonaktif)."),
        },
    };
    let Ok(pickup_reminder_days) = parse_day_count(form.pickup_reminder_days.as_deref(), 60) else {
        invalid!(pickup_reminder_days => "Isi angka 1 sampai 60 hari, atau kosongkan untuk nonaktif.");
    };
    let Ok(storage_fee_start_days) = parse_day_count(form.storage_fee_start_days.as_deref(), 90) else {
        invalid!(storage_fee_start_days => "Isi angka 1 sampai 90 hari, atau kosongkan untuk nonaktif.");
    };
    let storage_fee_per_day = match form
        .storage_fee_per_day
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        None => 0,
        Some(v) => match v.parse::<i32>() {
            Ok(n) if (0..=500_000).contains(&n) => n,
            _ => invalid!(storage_fee_per_day => "Isi nominal 0 sampai Rp500.000 per hari."),
        },
    };
    if storage_fee_per_day > 0 && storage_fee_start_days.is_none() {
        invalid!(storage_fee_start_days => "Isi mulai hari ke berapa biaya simpan berlaku.");
    }
    Ok(ProSettings {
        warranty_days,
        pickup_reminder_days,
        storage_fee_start_days,
        storage_fee_per_day,
    })
}

pub async fn edit(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_owner(&user, session).await?;
    dashboard::share_chrome(&request, &user, &scope, "profile").await?;
    head::merge(Head::new().title("Profil toko").robots(Robots::None));

    let primary_branch = Branch::for_shop(&scope).order_by(Branch::id.asc()).first().await?;
    let whatsapp_value = primary_branch
        .as_ref()
        .and_then(|b| b.whatsapp.as_deref())
        .map(|w| {
            w.strip_prefix("62")
                .map(|rest| format!("0{rest}"))
                .unwrap_or_else(|| w.to_owned())
        })
        .unwrap_or_default();

    Ok(view(
        "dashboard.profile.edit",
        data! {
            shop => scope.shop,
            branch => primary_branch,
            whatsapp_value,
        },
    ))
}

pub async fn update_profile(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<ProfileForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;

    let target_name = match form.name.as_deref().map(str::trim) {
        Some(raw) => {
            let len = raw.chars().count();
            if !(2..=100).contains(&len) {
                invalid!(name => "Nama toko 2–100 karakter.");
            }
            raw.to_owned()
        }
        None => scope.shop.name.clone(),
    };

    let target_accent = match form.accent_color.as_deref().map(str::trim) {
        Some(raw) if !raw.is_empty() => {
            if let Some(msg) = accent_error(raw) {
                invalid!(accent_color => msg);
            }
            raw.to_owned()
        }
        Some(_) => invalid!(accent_color => "Pilih warna toko."),
        None => scope.shop.accent_color.clone(),
    };

    if !is_valid_order_prefix(&form.order_prefix) {
        invalid!(order_prefix => "Pakai 2–5 huruf, misal SKL.");
    }

    let Some(wa) = normalize_whatsapp(&form.whatsapp) else {
        invalid!(whatsapp => "Isi nomor WA toko, misal 0812 3456 7890.");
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

    let pro = if scope.shop.is_pro() {
        Some(parse_pro_settings(&form)?)
    } else {
        None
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
    if shop.name != target_name {
        changed_fields.push("name");
    }
    if shop.description != form.description {
        changed_fields.push("description");
    }
    if shop.accent_color != target_accent {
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
    // Non-Pro shops keep their stored values untouched (PRD Free vs Pro).
    let pro = pro.unwrap_or(ProSettings {
        warranty_days: shop.warranty_days,
        pickup_reminder_days: shop.pickup_reminder_days,
        storage_fee_start_days: shop.storage_fee_start_days,
        storage_fee_per_day: shop.storage_fee_per_day,
    });
    if shop.warranty_days != pro.warranty_days {
        changed_fields.push("warranty_days");
    }
    if shop.pickup_reminder_days != pro.pickup_reminder_days {
        changed_fields.push("pickup_reminder_days");
    }
    if shop.storage_fee_start_days != pro.storage_fee_start_days {
        changed_fields.push("storage_fee_start_days");
    }
    if shop.storage_fee_per_day != pro.storage_fee_per_day {
        changed_fields.push("storage_fee_per_day");
    }

    update!(shop {
        name: target_name,
        description: form.description,
        accent_color: target_accent,
        order_prefix: form.order_prefix,
        instagram,
        tiktok,
        logo: target_logo,
        banner: target_banner,
        warranty_days: pro.warranty_days,
        pickup_reminder_days: pro.pickup_reminder_days,
        storage_fee_start_days: pro.storage_fee_start_days,
        storage_fee_per_day: pro.storage_fee_per_day,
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
