use laravel::head::{self, Head, Robots};
use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::validation::{Field, InvalidInput, RuleError, ValidationRule, invalid};

use crate::actions::wizard::{self, CreateShopInput, ServiceDraft};
use crate::config::janjiyan::JanjiyanConfig;
use crate::models::{DayHours, OpeningHours, PlatformSetting, Service, Shop, User};
use crate::services::{maps, qris};
use crate::support::host::shop_origin;
use crate::support::owner_wa;
use crate::support::shop_rules::{
    SAMPLE_SERVICES, TIMEZONES, accent_error, is_supported_timezone, is_valid_hhmm, normalize_whatsapp, slug_error,
};
use crate::support::tenant::ShopScope;

struct ShopSlugRule;

impl ValidationRule for ShopSlugRule {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(value) = field.value.and_then(|v| v.as_str()) else {
            return Ok(());
        };
        if let Some(message) = slug_error(value) {
            return Err(field.reject(message));
        }
        Ok(())
    }
}

struct AccentColorRule;

impl ValidationRule for AccentColorRule {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(value) = field.value.and_then(|v| v.as_str()) else {
            return Ok(());
        };
        if let Some(message) = accent_error(value) {
            return Err(field.reject(message));
        }
        Ok(())
    }
}

struct WhatsappRule;

impl ValidationRule for WhatsappRule {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(value) = field.value.and_then(|v| v.as_str()) else {
            return Ok(());
        };
        if normalize_whatsapp(value).is_none() {
            return Err(field.reject("Isi nomor WA toko, misal 0812 3456 7890."));
        }
        Ok(())
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct Step1Form {
    #[validate(
        required.message("Isi nama toko."),
        min_length(2).message("Isi nama toko (2–100 karakter)."),
        max_length(100).message("Isi nama toko (2–100 karakter).")
    )]
    pub name: String,
    #[transform(lowercase)]
    #[validate(
        bail,
        required.message("Isi alamat halaman toko."),
        ShopSlugRule,
        unique(Shop::slug).message("Alamat ini sudah dipakai toko lain.")
    )]
    pub slug: String,
    #[transform(lowercase)]
    #[validate(required.message("Pilih warna toko."), AccentColorRule)]
    pub accent_color: String,
    #[validate(
        required.message("Isi nama cabang."),
        min_length(2).message("Isi nama cabang (2–100 karakter)."),
        max_length(100).message("Isi nama cabang (2–100 karakter).")
    )]
    pub branch_name: String,
    #[validate(max_length(500).message("Alamat terlalu panjang."))]
    pub address: Option<String>,
    #[validate(required.message("Isi nomor WA toko."), WhatsappRule)]
    pub whatsapp: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Step2Form {
    #[validate(required.message("Pilih zona waktu."))]
    pub timezone: String,
    #[serde(default)]
    pub open_mon: bool,
    pub from_mon: Option<String>,
    pub to_mon: Option<String>,
    #[serde(default)]
    pub open_tue: bool,
    pub from_tue: Option<String>,
    pub to_tue: Option<String>,
    #[serde(default)]
    pub open_wed: bool,
    pub from_wed: Option<String>,
    pub to_wed: Option<String>,
    #[serde(default)]
    pub open_thu: bool,
    pub from_thu: Option<String>,
    pub to_thu: Option<String>,
    #[serde(default)]
    pub open_fri: bool,
    pub from_fri: Option<String>,
    pub to_fri: Option<String>,
    #[serde(default)]
    pub open_sat: bool,
    pub from_sat: Option<String>,
    pub to_sat: Option<String>,
    #[serde(default)]
    pub open_sun: bool,
    pub from_sun: Option<String>,
    pub to_sun: Option<String>,
}

#[laravel::input]
pub struct ServiceRowInput {
    #[validate(
        required.message("Isi nama layanan."),
        min_length(2).message("Isi nama layanan (2–100 karakter)."),
        max_length(100).message("Isi nama layanan (2–100 karakter).")
    )]
    pub name: String,
    #[validate(
        required.message("Isi harga layanan."),
        min_value(0).message("Harga minimal Rp0."),
        max_value(10_000_000).message("Harga maksimal Rp10 juta.")
    )]
    pub price: Option<i32>,
    #[validate(
        required.message("Isi estimasi hari."),
        min_value(0).message("Estimasi 0–60 hari."),
        max_value(60).message("Estimasi 0–60 hari.")
    )]
    pub est_days: Option<i32>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Step3Form {
    #[validate(
        required.message("Tambahkan minimal satu layanan."),
        min_items(1).message("Tambahkan minimal satu layanan."),
        max_items(50).message("Maksimal 50 layanan.")
    )]
    pub services: Vec<ServiceRowInput>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Step4Form {
    pub skip: Option<String>,
    pub qris: Option<String>,
    #[validate(
        image.message("File harus berupa gambar."),
        max_kilobytes(5120).message("Ukuran gambar maksimal 5 MB.")
    )]
    pub image: Option<UploadedFile>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Step5Form {
    pub skip: Option<String>,
    pub maps: Option<String>,
    pub place_id: Option<String>,
}

const PRESET_COLORS: &[(&str, &str)] = &[
    ("#141414", "Hitam"),
    ("#16423c", "Hijau tua"),
    ("#1e3a8a", "Biru tua"),
    ("#7c2d12", "Cokelat"),
    ("#6b21a8", "Ungu"),
    ("#9f1239", "Merah marun"),
];

async fn require_owner_scope(user: &User, session: &Session) -> laravel::Result<Option<ShopScope>> {
    let preferred_shop_id: Option<u64> = session.get("current_shop_id");
    let Some(scope) = ShopScope::resolve(user, preferred_shop_id).await? else {
        return Ok(None);
    };
    scope.require_owner()?;
    Ok(Some(scope))
}

pub async fn step1(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Response> {
    if ShopScope::resolve(&user, session.get("current_shop_id"))
        .await?
        .is_some()
    {
        return Ok(redirect!(step2).into_response());
    }
    if ShopScope::is_suspended_member(&user).await? {
        return Ok(Redirect::to("/ditangguhkan").into_response());
    }
    if ShopScope::is_locked_staff(&user).await? {
        return Ok(redirect!(crate::http::handlers::staff::locked).into_response());
    }

    head::merge(Head::new().title("Buat Toko").robots(Robots::None));

    Ok(view(
        "wizard.step1",
        data! {
            account_email => user.email,
            presets => PRESET_COLORS,
        },
    )
    .into_response())
}

pub async fn store_step1(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<Step1Form>,
) -> laravel::Result<Redirect> {
    if ShopScope::resolve(&user, session.get("current_shop_id"))
        .await?
        .is_some()
    {
        return Ok(redirect!(step2));
    }
    if ShopScope::is_locked_staff(&user).await? || ShopScope::is_suspended_member(&user).await? {
        return Err(laravel::abort(403));
    }

    let Some(whatsapp) = normalize_whatsapp(&form.whatsapp) else {
        invalid!(whatsapp => "Isi nomor WA toko, misal 0812 3456 7890.");
    };

    let created = wizard::create_shop(
        &user,
        CreateShopInput {
            name: form.name,
            slug: form.slug,
            accent_color: form.accent_color,
            branch_name: form.branch_name,
            address: form.address,
            whatsapp,
        },
    )
    .await?;

    let (shop, _) = match created {
        Ok(pair) => pair,
        Err(_) => invalid!(slug => "Alamat ini sudah dipakai toko lain."),
    };

    session.put("current_shop_id", shop.id);

    Ok(redirect!(step2))
}

pub async fn step2(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Response> {
    let Some(scope) = require_owner_scope(&user, &session).await? else {
        return Ok(redirect!(step1).into_response());
    };

    head::merge(Head::new().title("Jam Buka").robots(Robots::None));

    let hours = scope
        .shop
        .opening_hours
        .clone()
        .unwrap_or_else(OpeningHours::default_daily);

    let days = [
        ("mon", "Senin", hours.mon),
        ("tue", "Selasa", hours.tue),
        ("wed", "Rabu", hours.wed),
        ("thu", "Kamis", hours.thu),
        ("fri", "Jumat", hours.fri),
        ("sat", "Sabtu", hours.sat),
        ("sun", "Minggu", hours.sun),
    ]
    .into_iter()
    .map(|(key, label, h)| {
        let (is_open, open, close) = match h {
            Some(d) => (true, d.open, d.close),
            None => (false, "09:00".to_owned(), "18:00".to_owned()),
        };
        serde_json::json!({
            "key": key,
            "label": label,
            "is_open": is_open,
            "open": open,
            "close": close,
        })
    })
    .collect::<Vec<_>>();

    Ok(view(
        "wizard.step2",
        data! {
            days,
            timezone => scope.shop.timezone,
            timezones => TIMEZONES,
        },
    )
    .into_response())
}

pub async fn store_step2(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<Step2Form>,
) -> laravel::Result<Redirect> {
    let Some(scope) = require_owner_scope(&user, &session).await? else {
        return Ok(redirect!(step1));
    };

    let mut errors = InvalidInput::new();

    if !is_supported_timezone(&form.timezone) {
        errors.add("timezone", "Pilih zona waktu.");
    }

    let parse_day = |key: &str,
                     is_open: bool,
                     from: Option<&str>,
                     to: Option<&str>,
                     errors: &mut InvalidInput|
     -> Option<DayHours> {
        if !is_open {
            return None;
        }
        let open = from.unwrap_or("").trim();
        let close = to.unwrap_or("").trim();
        if !is_valid_hhmm(open) || !is_valid_hhmm(close) {
            errors.add(key, "Isi jam buka dan tutup.");
            return None;
        }
        if close <= open {
            errors.add(key, "Jam tutup harus setelah jam buka.");
            return None;
        }
        Some(DayHours {
            open: open.to_owned(),
            close: close.to_owned(),
        })
    };

    let hours = OpeningHours {
        mon: parse_day(
            "mon",
            form.open_mon,
            form.from_mon.as_deref(),
            form.to_mon.as_deref(),
            &mut errors,
        ),
        tue: parse_day(
            "tue",
            form.open_tue,
            form.from_tue.as_deref(),
            form.to_tue.as_deref(),
            &mut errors,
        ),
        wed: parse_day(
            "wed",
            form.open_wed,
            form.from_wed.as_deref(),
            form.to_wed.as_deref(),
            &mut errors,
        ),
        thu: parse_day(
            "thu",
            form.open_thu,
            form.from_thu.as_deref(),
            form.to_thu.as_deref(),
            &mut errors,
        ),
        fri: parse_day(
            "fri",
            form.open_fri,
            form.from_fri.as_deref(),
            form.to_fri.as_deref(),
            &mut errors,
        ),
        sat: parse_day(
            "sat",
            form.open_sat,
            form.from_sat.as_deref(),
            form.to_sat.as_deref(),
            &mut errors,
        ),
        sun: parse_day(
            "sun",
            form.open_sun,
            form.from_sun.as_deref(),
            form.to_sun.as_deref(),
            &mut errors,
        ),
    };

    if !errors.is_empty() {
        return Err(errors.into());
    }

    wizard::save_opening_hours(&scope, hours, &form.timezone).await?;

    Ok(redirect!(step3))
}

pub async fn step3(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Response> {
    let session = request.session()?;
    let Some(scope) = require_owner_scope(&user, session).await? else {
        return Ok(redirect!(step1).into_response());
    };

    head::merge(Head::new().title("Layanan dan Harga").robots(Robots::None));

    let existing = Service::for_shop(&scope)
        .order_by(Service::sort_order.asc())
        .order_by(Service::id.asc())
        .get()
        .await?;

    let rows: Vec<serde_json::Value> = if existing.is_empty() {
        vec![serde_json::json!({ "name": "", "price": "", "est_days": 3 })]
    } else {
        existing
            .into_iter()
            .map(|s| serde_json::json!({ "name": s.name, "price": s.price, "est_days": s.est_days }))
            .collect()
    };

    let sample_rows: Vec<serde_json::Value> = SAMPLE_SERVICES
        .iter()
        .map(|(name, price, est_days)| serde_json::json!({ "name": name, "price": price, "est_days": est_days }))
        .collect();

    let config = laravel::config();
    let root_domain = &config.section::<JanjiyanConfig>().root_domain;
    let public_url = shop_origin(&request.origin(), root_domain, &scope.shop.slug);

    Ok(view(
        "wizard.step3",
        data! {
            rows,
            sample_rows,
            shop_slug => scope.shop.slug,
            public_url,
        },
    )
    .into_response())
}

pub async fn store_step3(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<Step3Form>,
) -> laravel::Result<Redirect> {
    let Some(scope) = require_owner_scope(&user, &session).await? else {
        return Ok(redirect!(step1));
    };

    let rows = form
        .services
        .into_iter()
        .map(|item| ServiceDraft {
            name: item.name,
            price: item.price.unwrap_or(0),
            est_days: item.est_days.unwrap_or(1),
        })
        .collect();

    wizard::sync_services(&scope, rows).await?;

    Ok(redirect!(step4))
}

pub async fn step4(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Response> {
    let Some(scope) = require_owner_scope(&user, &session).await? else {
        return Ok(redirect!(step1).into_response());
    };

    head::merge(Head::new().title("QRIS Toko").robots(Robots::None));

    let saved_merchant = scope
        .shop
        .qris_static
        .as_deref()
        .and_then(|raw| qris::check_static_qris(raw).ok())
        .map(|info| info.merchant_name);

    Ok(view("wizard.step4", data! { saved_merchant }).into_response())
}

pub async fn store_step4(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<Step4Form>,
) -> laravel::Result<Redirect> {
    let Some(scope) = require_owner_scope(&user, &session).await? else {
        return Ok(redirect!(step1));
    };

    if form.skip.is_some() {
        return Ok(redirect!(step5));
    }

    let raw_qris = if let Some(file) = form.image {
        let bytes = file.bytes().await?;
        match qris::decode_qr_image(&bytes) {
            Ok(Some(decoded)) => decoded,
            Ok(None) => {
                invalid!(image => "QR tidak terbaca di gambar ini. Foto lebih dekat dan tegak, atau tempel teks QRIS.");
            }
            Err(_) => {
                invalid!(image => "Gambar tidak bisa dibuka. Coba foto lain.");
            }
        }
    } else if let Some(text) = form.qris {
        text
    } else {
        invalid!(qris => "Upload foto QRIS atau tempel teks QRIS.");
    };

    let info = match qris::check_static_qris(&raw_qris) {
        Ok(info) => info,
        Err(msg) => invalid!(qris => msg),
    };

    wizard::save_qris(&scope, &info.qris).await?;

    Ok(redirect!(step5))
}

pub async fn step5(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Response> {
    let Some(scope) = require_owner_scope(&user, &session).await? else {
        return Ok(redirect!(step1).into_response());
    };

    head::merge(Head::new().title("Google Maps").robots(Robots::None));

    Ok(view(
        "wizard.step5",
        data! {
            saved_maps_url => scope.shop.maps_url,
            saved_place_id => scope.shop.google_place_id,
        },
    )
    .into_response())
}

pub async fn store_step5(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<Step5Form>,
) -> laravel::Result<Redirect> {
    let Some(scope) = require_owner_scope(&user, &session).await? else {
        return Ok(redirect!(step1));
    };

    if form.skip.is_some() {
        return Ok(redirect!(step6));
    }

    let manual_place_id = form.place_id.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
    let maps_input = form.maps.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());

    if let Some(ref pid) = manual_place_id
        && !maps::is_place_id(pid)
    {
        invalid!(place_id => "Place ID biasanya diawali ChIJ. Salin ulang dari Place ID Finder.");
    }

    let mut resolved_place_id = manual_place_id;
    let mut saved_maps_url = None;

    if let Some(ref input) = maps_input {
        if maps::is_place_id(input) {
            if resolved_place_id.is_none() {
                resolved_place_id = Some(input.clone());
            }
        } else {
            if !maps::is_maps_url(input) || input.len() > 500 {
                invalid!(maps => "Tempel link dari Google Maps (Bagikan → Salin link).");
            }
            saved_maps_url = Some(input.clone());
            if resolved_place_id.is_none() {
                let (found, _) = maps::resolve_place_id(input).await;
                resolved_place_id = found;
            }
        }
    } else if resolved_place_id.is_none() {
        invalid!(maps => "Tempel link Google Maps toko.");
    }

    let Some(place_id) = resolved_place_id else {
        invalid!(place_id => "Place ID tidak ketemu dari link ini. Tempel Place ID secara langsung (diawali ChIJ).");
    };

    wizard::save_maps(&scope, &place_id, saved_maps_url.as_deref()).await?;

    Ok(redirect!(step6))
}

pub async fn step6(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Response> {
    let Some(mut scope) = require_owner_scope(&user, &session).await? else {
        return Ok(redirect!(step1).into_response());
    };

    head::merge(Head::new().title("Kabar WA").robots(Robots::None));

    let code = owner_wa::ensure_owner_wa_code(&mut scope.shop).await?;
    let wa_number = PlatformSetting::active_wa_number().await?;

    let opt_in_url = wa_number
        .as_deref()
        .map(|number| owner_wa::owner_opt_in_link(number, &code));
    let connected_phone = scope.shop.owner_wa_phone.as_deref().map(owner_wa::mask_phone);

    Ok(view(
        "wizard.step6",
        data! {
            code,
            opt_in_url,
            connected_phone,
        },
    )
    .into_response())
}
