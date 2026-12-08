use crate::config::janjiyan::JanjiyanConfig;
use std::collections::HashMap;

use laravel::head::{self, Head, Robots};
use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{ValidRequest, invalid};
use laravel::view::View;
use serde::Serialize;

use crate::actions::{payments, reviews, wa_optins, warranty};
use crate::http::handlers;
use crate::models::{
    Branch, DeliveryKind, GalleryPhoto, Order, OrderItem, OrderPhoto, OrderPhotoKind, OrderStatusLog, PayStatus, Plan,
    PlatformSetting, ProofStatus, Review, Service, Shop, ShopPhoto, WarrantyClaim,
};
use crate::services::{
    qris,
    uploads::{self, UploadKind},
};
use crate::support::format::{OpenStatus, format_date_short_id, format_datetime_tz, open_now};
use crate::support::host::Site;
use crate::support::order_code::is_valid_track_token;
use crate::support::order_rules::{ItemServiceSnapshot, slot_label};
use crate::support::order_status::{OrderStatus, label_of, load_shop_stages};
use crate::support::privacy::{first_name, mask_address};
use crate::support::receipt::{ReceiptAudience, build_receipt_data};
use crate::support::wa_templates::customer_opt_in_link;

#[derive(Serialize)]
struct LightboxSlide {
    kind: &'static str,
    id: String,
    src: Option<String>,
    alt: Option<String>,
    before_src: Option<String>,
    after_src: Option<String>,
    before_alt: Option<String>,
    after_alt: Option<String>,
    caption: Option<String>,
}

#[derive(Serialize)]
struct PublicReviewItem {
    id: u64,
    rating: i32,
    comment: Option<String>,
    customer_name: String,
}

#[derive(Serialize)]
struct ReviewsSummary {
    count: usize,
    average: String,
    items: Vec<PublicReviewItem>,
}

pub async fn show(slug: String) -> laravel::Result<View> {
    let Some(shop) = Shop::first_where(Shop::slug.eq(&slug)).await? else {
        return Err(laravel::abort(404));
    };

    if shop.is_suspended() {
        return Err(laravel::abort(404));
    }

    let branches = Branch::query()
        .filter(Branch::shop_id.eq(shop.id))
        .order_by(Branch::id.asc())
        .get()
        .await?;

    let services = Service::query()
        .filter(Service::shop_id.eq(shop.id) & Service::active.eq(true))
        .order_by(Service::sort_order.asc())
        .order_by(Service::id.asc())
        .get()
        .await?;

    let gallery_photos = GalleryPhoto::query()
        .filter(GalleryPhoto::shop_id.eq(shop.id))
        .order_by(GalleryPhoto::sort_order.asc())
        .order_by(GalleryPhoto::id.asc())
        .get()
        .await?;

    let shop_photos = ShopPhoto::query()
        .filter(ShopPhoto::shop_id.eq(shop.id))
        .order_by(ShopPhoto::sort_order.asc())
        .order_by(ShopPhoto::id.asc())
        .get()
        .await?;

    let loyalty_preview = crate::actions::loyalty::public_preview(&shop).await?;

    let visible_reviews = Review::query()
        .with(Review::customer)
        .filter(Review::shop_id.eq(shop.id) & Review::hidden.eq(false))
        .order_by(Review::created_at.desc())
        .order_by(Review::id.desc())
        .limit(20)
        .get()
        .await?;

    let total_reviews = Review::query()
        .filter(Review::shop_id.eq(shop.id) & Review::hidden.eq(false))
        .count()
        .await? as usize;

    let reviews_summary = if total_reviews > 0 && !visible_reviews.is_empty() {
        let sum: i64 = visible_reviews.iter().map(|r| i64::from(r.rating)).sum();
        let avg = (sum as f64) / (visible_reviews.len() as f64);
        let items = visible_reviews
            .into_iter()
            .map(|r| {
                let name = if r.customer.anonymized_at.is_none() {
                    first_name(&r.customer.name)
                } else {
                    "Pelanggan".to_owned()
                };
                PublicReviewItem {
                    id: r.id,
                    rating: r.rating,
                    comment: r.comment,
                    customer_name: name,
                }
            })
            .collect();
        ReviewsSummary {
            count: total_reviews,
            average: format!("{avg:.1}"),
            items,
        }
    } else {
        ReviewsSummary {
            count: 0,
            average: "0.0".to_owned(),
            items: Vec::new(),
        }
    };

    let primary_branch = branches.first().cloned();
    let open_status: Option<OpenStatus> = shop.opening_hours.as_ref().map(|h| open_now(h, &shop.timezone));

    let hours_list = shop.opening_hours.as_ref().map(|h| {
        let today_key = open_status.as_ref().map_or("", |s| s.today_key);
        [
            ("mon", "Senin", &h.mon),
            ("tue", "Selasa", &h.tue),
            ("wed", "Rabu", &h.wed),
            ("thu", "Kamis", &h.thu),
            ("fri", "Jumat", &h.fri),
            ("sat", "Sabtu", &h.sat),
            ("sun", "Minggu", &h.sun),
        ]
        .into_iter()
        .map(|(key, label, day)| {
            let text = match day {
                Some(d) => format!("{}–{}", d.open.replace(':', "."), d.close.replace(':', ".")),
                None => "Tutup".to_owned(),
            };
            serde_json::json!({
                "key": key,
                "label": label,
                "text": text,
                "is_open": day.is_some(),
                "is_today": key == today_key,
            })
        })
        .collect::<Vec<_>>()
    });

    let map_query = primary_branch
        .as_ref()
        .and_then(|b| b.address.as_deref())
        .filter(|addr| !addr.trim().is_empty())
        .map(|addr| format!("{}, {}", shop.name, addr));

    let maps_link = shop.maps_url.clone().or_else(|| {
        map_query.as_ref().map(|q| {
            let mut url = format!("https://www.google.com/maps/search/?api=1&query={}", urlencoded(q));
            if let Some(ref pid) = shop.google_place_id {
                url.push_str(&format!("&query_place_id={}", urlencoded(pid)));
            }
            url
        })
    });

    let wa_href = primary_branch.as_ref().and_then(|b| b.whatsapp.as_deref()).map(|wa| {
        let text = format!("Halo {}, saya mau tanya soal cuci sepatu.", shop.name);
        format!("https://wa.me/{wa}?text={}", urlencoded(&text))
    });

    let mut tabs: Vec<serde_json::Value> = vec![serde_json::json!({ "id": "layanan", "label": "Layanan" })];
    if loyalty_preview.is_some() {
        tabs.push(serde_json::json!({ "id": "loyalti", "label": "Kartu stempel" }));
    }
    if !gallery_photos.is_empty() {
        tabs.push(serde_json::json!({ "id": "hasil", "label": "Hasil kerja" }));
    }
    if !shop_photos.is_empty() {
        tabs.push(serde_json::json!({ "id": "foto", "label": "Foto toko" }));
    }
    if reviews_summary.count > 0 {
        tabs.push(serde_json::json!({ "id": "ulasan", "label": "Ulasan" }));
    }
    if hours_list.is_some() {
        tabs.push(serde_json::json!({ "id": "jam", "label": "Jam buka" }));
    }
    if map_query.is_some() {
        tabs.push(serde_json::json!({ "id": "lokasi", "label": "Lokasi" }));
    }

    let banner_slides = shop
        .banner
        .as_ref()
        .map(|b| {
            vec![LightboxSlide {
                kind: "single",
                id: "banner".to_owned(),
                src: Some(uploads::image_url(b)),
                alt: Some(format!("Banner {}", shop.name)),
                before_src: None,
                after_src: None,
                before_alt: None,
                after_alt: None,
                caption: Some(shop.name.clone()),
            }]
        })
        .unwrap_or_default();

    let gallery_slides: Vec<LightboxSlide> = gallery_photos
        .iter()
        .enumerate()
        .map(|(i, g)| LightboxSlide {
            kind: "pair",
            id: format!("gallery-{}", g.id),
            src: None,
            alt: None,
            before_src: Some(uploads::image_url(&g.before_photo)),
            after_src: Some(uploads::image_url(&g.after_photo)),
            before_alt: Some(match &g.caption {
                Some(c) => format!("Sebelum: {c}"),
                None => format!("Sebelum · hasil kerja {}", i + 1),
            }),
            after_alt: Some(match &g.caption {
                Some(c) => format!("Sesudah: {c}"),
                None => format!("Sesudah · hasil kerja {}", i + 1),
            }),
            caption: g.caption.clone(),
        })
        .collect();

    let photo_slides: Vec<LightboxSlide> = shop_photos
        .iter()
        .enumerate()
        .map(|(i, p)| LightboxSlide {
            kind: "single",
            id: format!("photo-{}", p.id),
            src: Some(uploads::image_url(&p.photo)),
            alt: Some(
                p.caption
                    .clone()
                    .unwrap_or_else(|| format!("Foto {} {}", shop.name, i + 1)),
            ),
            before_src: None,
            after_src: None,
            before_alt: None,
            after_alt: None,
            caption: p.caption.clone(),
        })
        .collect();

    let lightbox_groups = serde_json::json!({
        "banner": banner_slides,
        "gallery": gallery_slides,
        "photos": photo_slides,
    });
    let lightbox_groups_json = serde_json::to_string(&lightbox_groups).unwrap_or_else(|_| "{}".to_owned());

    let hero_gallery = gallery_photos.first().cloned();
    let has_photo_hero = shop.banner.is_some() || hero_gallery.is_some();
    let has_bottom_bar = wa_href.is_some() || !services.is_empty();
    let shop_accent_color = shop.accent_color.clone();
    let description = shop
        .description
        .clone()
        .unwrap_or_else(|| format!("Layanan cuci sepatu {}.", shop.name));

    head::merge(
        Head::new()
            .title(format!("{} · cuci sepatu", shop.name))
            .description(description),
    );

    Ok(view(
        "shop.show",
        data! {
            shop_accent_color,
            shop_name => shop.name,
            shop_slug => shop.slug,
            shop_description => shop.description,
            shop_logo => shop.logo,
            shop_banner => shop.banner,
            shop_timezone => shop.timezone,
            shop_instagram => shop.instagram,
            shop_tiktok => shop.tiktok,
            shop_plan => shop.plan,
            primary_branch,
            branches,
            services,
            gallery_photos,
            hero_gallery,
            shop_photos,
            loyalty_preview,
            reviews_summary,
            hours_list,
            is_open_now => open_status.as_ref().map(|s| s.open),
            closes_at => open_status.as_ref().and_then(|s| s.closes_at.clone()),
            opens_at => open_status.as_ref().and_then(|s| s.opens_at.clone()),
            map_query,
            maps_link,
            wa_href,
            tabs,
            lightbox_groups_json,
            has_photo_hero,
            has_bottom_bar,
        },
    ))
}

fn urlencoded(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char);
            }
            b' ' => out.push_str("%20"),
            other => {
                use std::fmt::Write;
                let _ = write!(out, "%{other:02X}");
            }
        }
    }
    out
}

#[derive(Serialize)]
struct TrackPhotoView {
    kind_label: &'static str,
    url: String,
}

#[derive(Serialize)]
struct TrackItemView {
    id: u64,
    pair_no: i32,
    price: i32,
    condition_note: Option<String>,
    services: Vec<ItemServiceSnapshot>,
    photos: Vec<TrackPhotoView>,
    /// Before + an after the shop marked shareable (PRD B3); otherwise no share button.
    share: Option<SharePairView>,
}

#[derive(Serialize)]
struct SharePairView {
    before_url: String,
    after_url: String,
    service_label: String,
}

#[derive(Serialize)]
struct TrackLogView {
    label: String,
    note: Option<String>,
    created_at_iso: String,
    created_at_label: String,
    is_latest: bool,
}

#[derive(Serialize)]
struct TrackQrisView {
    merchant_name: String,
    amount: i64,
    qr_data_url: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct PaymentProofForm {
    #[validate(
        required.message("Pilih foto bukti pembayaran terlebih dahulu."),
        image.message("File harus berupa gambar (JPG, PNG, GIF, atau WebP)."),
        max_kilobytes(5120).message("Ukuran gambar maksimal 5 MB.")
    )]
    pub proof: UploadedFile,
}

#[laravel::input]
#[validate(anyone)]
pub struct ReviewForm {
    pub rating: Option<i32>,
    #[validate(max_length(600))]
    pub comment: Option<String>,
}

/// Public review on the track link (PRD B2): 10 per minute per IP and 3 per 10 minutes per link.
pub async fn store_review(Params(token): Params<String>, input: ValidRequest<ReviewForm>) -> laravel::Result<Redirect> {
    let Site::Shop { slug } = crate::http::middleware::site::current_site() else {
        return Err(laravel::abort(404));
    };
    let Some(shop) = Shop::first_where(Shop::slug.eq(&slug)).await? else {
        return Err(laravel::abort(404));
    };
    if shop.is_suspended() {
        return Err(laravel::abort(404));
    }
    let (form, request) = input.into_parts();
    let ip = request.ip();
    let limited = rate_limit::attempt(&format!("review-ip:{ip}"), Limit::per_minute(10))
        .await?
        .is_err()
        || rate_limit::attempt(&format!("review-token:{token}"), Limit::per(3, 10.minutes()))
            .await?
            .is_err();
    if limited {
        invalid!(rating => "Terlalu banyak percobaan. Tunggu sebentar lalu coba lagi.");
    }
    let comment: String = form.comment.unwrap_or_default().chars().take(600).collect();
    match reviews::submit_review(&shop, &token, form.rating.unwrap_or(0), &comment).await? {
        Ok(()) => Ok(Redirect::to(format!("/t/{token}#ulasan")).with("status", "Terima kasih atas ulasanmu.")),
        Err(msg) => invalid!(rating => msg),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct WarrantyClaimForm {
    pub item_id: Option<u64>,
    #[validate(required.message("Tulis alasan klaim garansi (5 sampai 500 karakter)."))]
    pub reason: String,
    #[validate(
        image.message("File harus berupa gambar (JPG, PNG, GIF, atau WebP)."),
        max_kilobytes(5120).message("Ukuran gambar maksimal 5 MB.")
    )]
    pub photo: Option<UploadedFile>,
}

#[derive(Serialize)]
struct TrackWarrantyView {
    active: bool,
    days: i32,
    expires_label: Option<String>,
    items: Vec<WarrantyItemOption>,
    claims: Vec<WarrantyClaimSummary>,
}

#[derive(Serialize)]
struct WarrantyItemOption {
    id: u64,
    pair_no: i32,
    label: String,
}

#[derive(Serialize)]
struct WarrantyClaimSummary {
    code: String,
    track_token: String,
    reason: String,
    created_label: String,
}

/// Short review link (e.g. in the "order selesai" WA notice) -> review part of the track page.
pub async fn review_link(Params(token): Params<String>) -> Redirect {
    Redirect::to(format!("/t/{}#ulasan", urlencoded(&token)))
}

pub async fn track(Params(token): Params<String>) -> laravel::Result<View> {
    let Site::Shop { slug } = crate::http::middleware::site::current_site() else {
        return Ok(handlers::not_found_page("track", "Order tidak ditemukan"));
    };

    let Some(shop) = Shop::first_where(Shop::slug.eq(&slug)).await? else {
        return Ok(handlers::not_found_page("track", "Order tidak ditemukan"));
    };

    // Tracking links keep working while a shop is suspended (Next parity).
    if !is_valid_track_token(&token) {
        return Ok(handlers::not_found_page("track", "Order tidak ditemukan"));
    }

    let Some(order) = Order::query()
        .with(Order::customer)
        .with(Order::branch)
        .filter(Order::shop_id.eq(shop.id) & Order::track_token.eq(&token))
        .first()
        .await?
    else {
        return Ok(handlers::not_found_page("track", "Order tidak ditemukan"));
    };

    let stages = load_shop_stages(shop.id).await?;
    let status_label = label_of(&stages, order.status);
    let status_tone = order.status.badge_tone();

    let mut raw_items = OrderItem::query()
        .filter(OrderItem::order_id.eq(order.id))
        .order_by(OrderItem::pair_no.asc())
        .get()
        .await?;
    raw_items.sort_by_key(|i| i.pair_no);

    let photos = OrderPhoto::query()
        .filter(OrderPhoto::order_id.eq(order.id))
        .order_by(OrderPhoto::id.asc())
        .get()
        .await?;

    let token_suffix = format!("?t={}", urlencoded(&order.track_token));
    let mut photos_by_item: HashMap<u64, Vec<TrackPhotoView>> = HashMap::new();
    let mut share_before: HashMap<u64, String> = HashMap::new();
    let mut share_after: HashMap<u64, String> = HashMap::new();
    for p in photos {
        let url = format!("{}{}", uploads::image_url(&p.path), token_suffix);
        match p.kind {
            OrderPhotoKind::Before => {
                share_before.entry(p.item_id).or_insert_with(|| url.clone());
            }
            OrderPhotoKind::After if p.share_allowed => {
                share_after.entry(p.item_id).or_insert_with(|| url.clone());
            }
            OrderPhotoKind::After => {}
        }
        let kind_label = if p.kind == OrderPhotoKind::Before {
            "Sebelum"
        } else {
            "Sesudah"
        };
        photos_by_item
            .entry(p.item_id)
            .or_default()
            .push(TrackPhotoView { kind_label, url });
    }

    let items: Vec<TrackItemView> = raw_items
        .into_iter()
        .map(|it| {
            let share = match (share_before.remove(&it.id), share_after.remove(&it.id)) {
                (Some(before_url), Some(after_url)) => Some(SharePairView {
                    before_url,
                    after_url,
                    service_label: it
                        .services
                        .0
                        .iter()
                        .map(|s| s.name.as_str())
                        .collect::<Vec<_>>()
                        .join(" + "),
                }),
                _ => None,
            };
            TrackItemView {
                id: it.id,
                pair_no: it.pair_no,
                price: it.price,
                condition_note: it.condition_note,
                services: it.services.0,
                photos: photos_by_item.remove(&it.id).unwrap_or_default(),
                share,
            }
        })
        .collect();

    let raw_logs = OrderStatusLog::query()
        .filter(OrderStatusLog::order_id.eq(order.id))
        .order_by(OrderStatusLog::id.asc())
        .get()
        .await?;
    let log_count = raw_logs.len();
    let logs: Vec<TrackLogView> = raw_logs
        .into_iter()
        .enumerate()
        .map(|(idx, l)| TrackLogView {
            label: label_of(&stages, l.to_status),
            note: l.note,
            created_at_iso: l.created_at.to_string(),
            created_at_label: format_datetime_tz(l.created_at, &shop.timezone),
            is_latest: idx + 1 == log_count,
        })
        .collect();

    let customer_first_name = first_name(&order.customer.name);
    let masked_address = order
        .pickup_address
        .as_deref()
        .map(mask_address)
        .filter(|s| !s.is_empty());

    let est_ready_text = if let Some(d) = order.est_ready_date {
        format_date_short_id(d)
    } else if order.est_days > 0 {
        format!("{} hari setelah diterima", order.est_days)
    } else {
        "Menunggu konfirmasi toko".to_owned()
    };

    let branch_wa = match order.branch.whatsapp.as_deref() {
        Some(wa) if !wa.is_empty() => Some(wa.to_owned()),
        _ => Branch::query()
            .filter(Branch::shop_id.eq(shop.id))
            .order_by(Branch::id.asc())
            .value(Branch::whatsapp)
            .await?
            .flatten(),
    };
    let wa_href = branch_wa.map(|wa| {
        let msg = format!("Halo {}, saya mau tanya soal order {}.", shop.name, order.code);
        format!("https://wa.me/{wa}?text={}", urlencoded(&msg))
    });

    let can_pay = order.pay_status == PayStatus::BelumBayar
        && order.total > 0
        && !matches!(order.status, OrderStatus::Ditolak | OrderStatus::Batal);

    let qris = if can_pay
        && let Some(ref static_qris) = shop.qris_static
        && let Ok(dyn_qris) = qris::to_dynamic_qris(static_qris, i64::from(order.total))
        && let Ok(qr_data_url) = qris::render_qr_png_data_url(&dyn_qris.qris)
    {
        Some(TrackQrisView {
            merchant_name: dyn_qris.merchant_name,
            amount: dyn_qris.amount,
            qr_data_url,
        })
    } else {
        None
    };

    let latest_proof = payments::latest_proof_for_order(shop.id, order.id).await?;
    let rejected_reason = latest_proof
        .filter(|p| p.status == ProofStatus::Ditolak)
        .and_then(|p| p.reject_reason);
    let is_waiting_verification = order.pay_status == PayStatus::MenungguVerifikasi;

    let (wa_opt_in_href, is_wa_opted_in) =
        if shop.plan == Plan::Pro && !matches!(order.status, OrderStatus::Ditolak | OrderStatus::Batal) {
            let active_number = PlatformSetting::active_wa_number().await?;
            let href = active_number.map(|num| customer_opt_in_link(&num, &order.code));
            let min_ts = PlatformSetting::min_optin_timestamp().await?;
            let opted = wa_optins::is_customer_opted_in(shop.id, &order.customer.phone, min_ts).await?;
            (href, opted)
        } else {
            (None, false)
        };

    let warranty = {
        let completed = if order.status == OrderStatus::Selesai {
            Some(warranty::completed_at_of(&order).await?)
        } else {
            None
        };
        let win = warranty::warranty_window(&shop, &order, completed, laravel::now().into());
        let claims: Vec<WarrantyClaimSummary> = if win.enabled {
            let mut out = Vec::new();
            for claim in WarrantyClaim::query()
                .filter(WarrantyClaim::shop_id.eq(shop.id) & WarrantyClaim::source_order_id.eq(order.id))
                .order_by(WarrantyClaim::id.desc())
                .get()
                .await?
            {
                if let Some(w) = Order::find(claim.warranty_order_id).await? {
                    out.push(WarrantyClaimSummary {
                        code: w.code,
                        track_token: w.track_token,
                        reason: claim.reason,
                        created_label: format_datetime_tz(claim.created_at, &shop.timezone),
                    });
                }
            }
            out
        } else {
            Vec::new()
        };
        (win.active || !claims.is_empty()).then(|| TrackWarrantyView {
            active: win.active,
            days: win.days,
            expires_label: win.expires_at.map(|ts| format_datetime_tz(ts, &shop.timezone)),
            items: items
                .iter()
                .map(|it| WarrantyItemOption {
                    id: it.id,
                    pair_no: it.pair_no,
                    label: it
                        .services
                        .iter()
                        .map(|s| s.name.as_str())
                        .collect::<Vec<_>>()
                        .join(" + "),
                })
                .collect(),
            claims,
        })
    };
    let can_reorder = shop.is_pro() && order.parent_order_id.is_none();
    let review_open = order.status == OrderStatus::Selesai;
    let review = if review_open {
        Review::first_where(Review::shop_id.eq(shop.id) & Review::order_id.eq(order.id))
            .await?
            .map(|r| data! { rating => r.rating, comment => r.comment })
    } else {
        None
    };
    let google_review_url = shop
        .google_place_id
        .as_deref()
        .filter(|p| !p.is_empty())
        .map(crate::services::maps::google_review_url);
    let stamp = crate::actions::loyalty::customer_card(&shop, order.customer_id).await?;

    head::merge(
        Head::new()
            .title(format!("Lacak {} · {}", order.code, shop.name))
            .robots(Robots::None),
    );

    let config = laravel::config();
    let shop_link = format!("{}.{}", shop.slug, config.section::<JanjiyanConfig>().root_domain);

    Ok(view(
        "shop.track",
        data! {
            warranty,
            can_reorder,
            review_open,
            review,
            google_review_url,
            stamp,
            shop_link,
            shop_accent_color => shop.accent_color,
            shop_name => shop.name,
            shop_logo => shop.logo,
            shop_is_free => shop.plan == Plan::Gratis,
            order_code => order.code,
            track_token => order.track_token,
            status_label,
            status_tone,
            customer_first_name,
            est_ready_text,
            pay_status_label => order.pay_status.label(),
            can_pay,
            qris,
            is_waiting_verification,
            rejected_reason,
            is_pickup => order.delivery == DeliveryKind::Pickup,
            pickup_zone_name => order.pickup_zone_name,
            pickup_date_label => order.pickup_date.map(format_date_short_id),
            pickup_slot_label => order.pickup_slot.as_deref().map(slot_label),
            masked_address,
            subtotal => order.subtotal,
            discount => order.discount,
            voucher_code => order.voucher_code,
            pickup_fee => order.pickup_fee,
            storage_fee => order.storage_fee,
            total => order.total,
            price_note => order.price_note,
            items,
            logs,
            wa_href,
            wa_opt_in_href,
            is_wa_opted_in,
        },
    ))
}

pub async fn store_proof(
    Params(token): Params<String>,
    input: ValidRequest<PaymentProofForm>,
) -> laravel::Result<Redirect> {
    let Site::Shop { slug } = crate::http::middleware::site::current_site() else {
        return Err(laravel::abort(404));
    };

    let Some(shop) = Shop::first_where(Shop::slug.eq(&slug)).await? else {
        return Err(laravel::abort(404));
    };

    if shop.is_suspended() || !is_valid_track_token(&token) {
        return Err(laravel::abort(404));
    }

    let Some(order) = Order::query()
        .filter(Order::shop_id.eq(shop.id) & Order::track_token.eq(&token))
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    let (form, request) = input.into_parts();
    rate_limit::attempt(
        &format!("payment-proof:order:{}:{}", order.id, request.ip()),
        Limit::per_hour(10),
    )
    .await??;

    let key = match uploads::save_uploaded_file(UploadKind::Proof, &form.proof).await? {
        Ok(key) => key,
        Err(err) => invalid!(proof => err.to_string()),
    };

    match payments::submit_payment_proof(shop.id, &token, &key).await? {
        Ok(_) => Ok(Redirect::to(format!("/t/{token}"))
            .with("status", "Bukti pembayaran terkirim. Toko akan segera memverifikasi.")),
        Err(msg) => {
            let _ = uploads::delete_image(Some(&key)).await;
            invalid!(proof => msg);
        }
    }
}

pub async fn nota(Params(token): Params<String>) -> laravel::Result<View> {
    let Site::Shop { slug } = crate::http::middleware::site::current_site() else {
        return Ok(handlers::not_found_page("track", "Order tidak ditemukan"));
    };

    let Some(shop) = Shop::first_where(Shop::slug.eq(&slug)).await? else {
        return Ok(handlers::not_found_page("track", "Order tidak ditemukan"));
    };

    if !is_valid_track_token(&token) {
        return Ok(handlers::not_found_page("track", "Order tidak ditemukan"));
    }

    let Some(order) = Order::query()
        .with(Order::customer)
        .with(Order::branch)
        .filter(Order::shop_id.eq(shop.id) & Order::track_token.eq(&token))
        .first()
        .await?
    else {
        return Ok(handlers::not_found_page("track", "Order tidak ditemukan"));
    };

    let stages = load_shop_stages(shop.id).await?;
    let items = OrderItem::query()
        .filter(OrderItem::order_id.eq(order.id))
        .order_by(OrderItem::pair_no.asc())
        .get()
        .await?;

    let mut receipt = build_receipt_data(&shop, &order, &items, &stages, ReceiptAudience::Public);
    if shop.plan == Plan::Pro
        && let Some(num) = PlatformSetting::active_wa_number().await?
    {
        receipt.wa_opt_in_href = Some(customer_opt_in_link(&num, &order.code));
        receipt.wa_opt_in_phone_display = Some(crate::support::format::phone_display(&num));
    }

    head::merge(
        Head::new()
            .title(format!("Nota {} · {}", order.code, shop.name))
            .robots(Robots::None),
    );

    Ok(view("receipt.show", receipt))
}

pub async fn store_warranty(
    Params(token): Params<String>,
    input: ValidRequest<WarrantyClaimForm>,
) -> laravel::Result<Redirect> {
    let Site::Shop { slug } = crate::http::middleware::site::current_site() else {
        return Err(laravel::abort(404));
    };
    let Some(shop) = Shop::first_where(Shop::slug.eq(&slug)).await? else {
        return Err(laravel::abort(404));
    };
    if shop.is_suspended() || !is_valid_track_token(&token) {
        return Err(laravel::abort(404));
    }

    let (form, _request) = input.into_parts();
    // Per-link cap on top of the per-IP route throttle, like the Next.js limiter.
    rate_limit::attempt(&format!("warranty-claim:{token}"), Limit::per_hour(6)).await??;

    let photo_path = match &form.photo {
        Some(file) => match uploads::save_uploaded_file(UploadKind::Order, file).await? {
            Ok(key) => Some(key),
            Err(err) => invalid!(photo => err.to_string()),
        },
        None => None,
    };
    let claim = warranty::ClaimInput {
        item_id: form.item_id,
        reason: form.reason,
        photo_path: photo_path.clone(),
    };
    match warranty::submit_claim(&shop, &token, claim).await? {
        Ok(created) => Ok(Redirect::to(format!("/t/{token}#garansi")).with(
            "status",
            format!(
                "Klaim garansi terkirim (Rp0). Order garansi baru {} sudah dibuat dan pemilik toko sudah dikabari.",
                created.code
            ),
        )),
        Err(msg) => {
            let _ = uploads::delete_image(photo_path.as_deref()).await;
            invalid!(reason => msg)
        }
    }
}
