use std::collections::HashMap;

use laravel::head::{self, Head};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::time::civil::Date;
use laravel::validation::{InvalidInput, invalid};
use serde::Serialize;

use crate::actions::orders::{self, OnlineOrderInput, OrderRejected};
use crate::actions::quota;
use crate::models::{Branch, DeliveryKind, PickupZone, Plan, Service, Shop};
use crate::support::format::{add_days, today_in};
use crate::support::host::Site;
use crate::support::order_rules::{
    MAX_QTY_PER_SERVICE, PICKUP_MAX_DAYS, PICKUP_MIN_DAYS, PICKUP_SLOTS, find_active_zone, is_valid_pickup_date,
    price_service_quantities, slot_label,
};
use crate::support::shop_rules::normalize_whatsapp;

#[laravel::query]
pub struct OrderPageQuery {
    pub layanan: Option<u64>,
    pub ulang: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct OnlineOrderForm {
    #[serde(default)]
    pub quantities: HashMap<String, i32>,
    #[validate(
        required.message("Pilih antar sendiri atau pickup."),
        one_of("antar_sendiri", "pickup").message("Pilih antar sendiri atau pickup.")
    )]
    pub delivery: String,
    pub pickup_address: Option<String>,
    pub pickup_zone_id: Option<u64>,
    pub pickup_date: Option<String>,
    pub pickup_slot: Option<String>,
    #[validate(
        required.message("Isi nama kamu (2–100 karakter)."),
        min_length(2).message("Isi nama kamu (2–100 karakter)."),
        max_length(100).message("Isi nama kamu (2–100 karakter).")
    )]
    pub name: String,
    #[validate(required.message("Isi nomor WA aktif, misal 0812 3456 7890."))]
    pub phone: String,
    #[validate(max_length(500).message("Catatan maksimal 500 karakter."))]
    pub note: Option<String>,
    #[validate(max_length(30).message("Kode voucher maksimal 30 karakter."))]
    pub voucher_code: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct VoucherPreviewForm {
    #[validate(required.message("Masukkan kode voucher."))]
    pub code: String,
    #[serde(default)]
    pub quantities: HashMap<String, i32>,
    pub phone: Option<String>,
}

#[derive(Serialize)]
struct SlotOption {
    value: &'static str,
    label: String,
}

async fn resolve_shop_from_site() -> laravel::Result<Shop> {
    let Site::Shop { slug } = crate::http::middleware::site::current_site() else {
        return Err(laravel::abort(404));
    };
    let Some(shop) = Shop::first_where(Shop::slug.eq(&slug)).await? else {
        return Err(laravel::abort(404));
    };
    if shop.is_suspended() {
        return Err(laravel::abort(404));
    }
    Ok(shop)
}

fn parse_picks(quantities: &HashMap<String, i32>) -> Vec<(u64, i32)> {
    let mut picks = Vec::new();
    for (key, &qty) in quantities {
        if let Ok(service_id) = key.parse::<u64>() {
            picks.push((service_id, qty));
        }
    }
    picks.sort_by_key(|(id, _)| *id);
    picks
}

pub async fn create_form(Query(query): Query<OrderPageQuery>) -> laravel::Result<Response> {
    let shop = resolve_shop_from_site().await?;

    let branches = Branch::query()
        .filter(Branch::shop_id.eq(shop.id))
        .order_by(Branch::id.asc())
        .get()
        .await?;
    let primary_branch = branches.first().cloned();

    let services = Service::query()
        .filter(Service::shop_id.eq(shop.id) & Service::active.eq(true))
        .order_by(Service::sort_order.asc())
        .order_by(Service::id.asc())
        .get()
        .await?;

    let zones = PickupZone::active_for_shop(shop.id).get().await?;
    let today = today_in(&shop.timezone);
    let min_date = add_days(today, PICKUP_MIN_DAYS).to_string();
    let max_date = add_days(today, PICKUP_MAX_DAYS).to_string();

    let initial_service_id = query.layanan.filter(|id| services.iter().any(|s| s.id == *id));

    let slots: Vec<SlotOption> = PICKUP_SLOTS
        .iter()
        .map(|&value| SlotOption {
            value,
            label: slot_label(value),
        })
        .collect();

    // Free branch at its monthly limit: the form becomes a WA chat button (PRD 2.4).
    let quota_full = match &primary_branch {
        Some(branch) => quota::branch_quota(&shop, branch.id).await?.full,
        None => false,
    };
    let has_order_form = !services.is_empty() && primary_branch.is_some() && !quota_full;
    let wa_href = primary_branch.as_ref().and_then(|b| b.whatsapp.as_deref()).map(|wa| {
        format!(
            "https://wa.me/{wa}?text=Halo%20{},%20saya%20mau%20pesan%20cuci%20sepatu.",
            shop.name
        )
    });

    let prefill = match query.ulang.as_deref() {
        Some(token) => crate::actions::orders::reorder_prefill(&shop, token).await?,
        None => None,
    };
    let reorder_banner = prefill.as_ref().map(|p| {
        let mut text = format!(
            "Diisi dari order {}. Periksa pilihan layanan lalu lengkapi nomor WA{} sebelum kirim.",
            p.source_code,
            if p.delivery == DeliveryKind::Pickup {
                " dan alamat penjemputan"
            } else {
                ""
            }
        );
        if p.skipped_services > 0 {
            text.push_str(&format!(" ({} layanan lama sudah tidak tersedia.)", p.skipped_services));
        }
        text
    });

    head::merge(Head::new().title(format!("Pesan · {}", shop.name)));

    Ok(view(
        "shop.order",
        data! {
            shop_accent_color => shop.accent_color,
            shop_name => shop.name,
            shop_slug => shop.slug,
            vouchers_enabled => shop.plan == Plan::Pro,
            has_order_form,
            quota_full,
            wa_href,
            services,
            zones,
            min_date,
            max_date,
            initial_service_id,
            reorder_banner,
            prefill_qty => prefill.as_ref().map(|p| p.quantities.clone()).unwrap_or_default(),
            prefill_delivery => prefill.as_ref().map_or("antar_sendiri", |p| if p.delivery == DeliveryKind::Pickup { "pickup" } else { "antar_sendiri" }),
            prefill_zone => prefill.as_ref().and_then(|p| p.zone_id).map(|id| id.to_string()).unwrap_or_default(),
            prefill_name => prefill.as_ref().map(|p| p.customer_first_name.clone()).unwrap_or_default(),
            slots,
            max_qty => MAX_QTY_PER_SERVICE,
        },
    )
    .into_response())
}

pub async fn store(Valid(form): Valid<OnlineOrderForm>) -> laravel::Result<Redirect> {
    let shop = resolve_shop_from_site().await?;
    let Some(branch) = Branch::query()
        .filter(Branch::shop_id.eq(shop.id))
        .order_by(Branch::id.asc())
        .first()
        .await?
    else {
        invalid!(picks => "Toko belum siap menerima order.");
    };

    let services = Service::query()
        .filter(Service::shop_id.eq(shop.id) & Service::active.eq(true))
        .get()
        .await?;
    let zones = PickupZone::active_for_shop(shop.id).get().await?;

    let mut errors = InvalidInput::new();

    let picks = parse_picks(&form.quantities);
    let priced = match price_service_quantities(&services, &picks) {
        Ok(p) => Some(p),
        Err(msg) => {
            errors.add("picks", msg);
            None
        }
    };

    let delivery = if form.delivery == "pickup" {
        DeliveryKind::Pickup
    } else {
        DeliveryKind::AntarSendiri
    };

    let mut pickup_address = None;
    let mut pickup_zone = None;
    let mut pickup_date = None;
    let mut pickup_slot = None;

    if delivery == DeliveryKind::Pickup {
        let addr = form.pickup_address.as_deref().map(str::trim).unwrap_or("");
        if addr.chars().count() < 10 {
            errors.add("pickup_address", "Isi alamat lengkap untuk penjemputan.");
        } else if addr.chars().count() > 500 {
            errors.add("pickup_address", "Alamat terlalu panjang.");
        } else {
            pickup_address = Some(addr.to_owned());
        }

        match form
            .pickup_zone_id
            .and_then(|zid| find_active_zone(&zones, zid).cloned())
        {
            Some(zone) => pickup_zone = Some(zone),
            None => {
                errors.add("pickup_zone_id", "Pilih zona pickup.");
            }
        }

        let today = today_in(&shop.timezone);
        let parsed_date = form.pickup_date.as_deref().and_then(|s| s.parse::<Date>().ok());
        match parsed_date {
            Some(date) if is_valid_pickup_date(date, today) => pickup_date = Some(date),
            _ => {
                errors.add(
                    "pickup_date",
                    format!("Pilih tanggal antara besok dan {PICKUP_MAX_DAYS} hari lagi."),
                );
            }
        }

        match form.pickup_slot.as_deref() {
            Some(slot) if PICKUP_SLOTS.contains(&slot) => pickup_slot = Some(slot.to_owned()),
            _ => {
                errors.add("pickup_slot", "Pilih rentang jam.");
            }
        }
    }

    let normalized_phone = normalize_whatsapp(&form.phone);
    if normalized_phone.is_none() {
        errors.add("phone", "Isi nomor WA aktif, misal 0812 3456 7890.");
    }

    if !errors.is_empty() {
        return Err(errors.into());
    }

    let phone = normalized_phone.unwrap();
    let priced = priced.unwrap();

    // Enforce 5 online orders per WA number per hour (PRD A2).
    rate_limit::attempt(&format!("online-order:wa:{phone}"), Limit::per_hour(5)).await??;

    let created = orders::create_online_order(
        &shop,
        &branch,
        OnlineOrderInput {
            priced,
            delivery,
            pickup_address,
            pickup_zone,
            pickup_date,
            pickup_slot,
            customer_name: form.name.trim().to_owned(),
            customer_phone: phone,
            customer_note: form.note.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()),
            voucher_code: form.voucher_code,
        },
    )
    .await?;

    let order = match created {
        Ok(order) => order,
        Err(OrderRejected::Voucher(msg)) => invalid!(voucher_code => msg),
        Err(OrderRejected::QuotaFull) => {
            invalid!(picks => "Order online toko ini sedang penuh bulan ini. Chat toko lewat WA, ya.")
        }
    };

    Ok(Redirect::to(format!("/t/{}", order.track_token)))
}

pub async fn preview_voucher(Valid(form): Valid<VoucherPreviewForm>) -> laravel::Result<Json<serde_json::Value>> {
    let shop = resolve_shop_from_site().await?;
    let services = Service::query()
        .filter(Service::shop_id.eq(shop.id) & Service::active.eq(true))
        .get()
        .await?;

    let picks = parse_picks(&form.quantities);
    let priced = match price_service_quantities(&services, &picks) {
        Ok(p) => p,
        Err(msg) => return Ok(Json(serde_json::json!({ "ok": false, "error": msg }))),
    };

    let phone = form.phone.as_deref().and_then(normalize_whatsapp);

    match orders::preview_voucher(&shop, &form.code, priced.subtotal, phone.as_deref()).await? {
        Ok((code, discount)) => Ok(Json(serde_json::json!({
            "ok": true,
            "code": code,
            "discount": discount,
            "subtotal": priced.subtotal,
        }))),
        Err(msg) => Ok(Json(serde_json::json!({
            "ok": false,
            "error": msg,
        }))),
    }
}
