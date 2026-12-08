use std::collections::{HashMap, HashSet};

use laravel::auth::Authenticated;
use laravel::head::{self, Head, Robots};
use laravel::http::{Json, UploadedFile};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use laravel::view::View;
use serde::Serialize;

use crate::actions::order_photos;
use crate::actions::orders::{self, OrderRejected, PriceAdjustment, StaffOrderInput};
use crate::actions::quota::{self, FREE_ORDER_LIMIT};
use crate::config::janjiyan::JanjiyanConfig;
use crate::http::handlers::dashboard;
use crate::models::{
    Branch, Customer, DeliveryKind, Order, OrderItem, OrderPhoto, OrderPhotoKind, OrderPolicy, OrderStatusLog,
    PayStatus, Plan, Service, Shop, User,
};
use crate::services::uploads::{self, UploadKind};
use crate::support::format::{add_days, format_date_short_id, format_datetime_tz, today_in};
use crate::support::host::shop_origin;
use crate::support::order_rules::{MAX_PAIRS, PairInput, price_pairs, slot_label};
use crate::support::order_status::{
    ACTIVE_STATUSES, CLOSED_STATUSES, OrderStatus, ResolvedStage, bulk_status_options, label_of, load_shop_stages,
    next_stage_for, status_options,
};
use crate::support::qr_label::{build_item_qr_code, parse_item_qr_payload};
use crate::support::receipt::{ReceiptAudience, build_receipt_data};
use crate::support::shop_rules::normalize_whatsapp;
use crate::support::tenant::ShopScope;
use crate::support::wa_templates::{
    CustomerNoticeEvent, CustomerNoticeInput, ManualTemplates, build_manual_wa_link, manual_notice_event_for_order,
    summarize_order_items as wa_summarize_items,
};

#[laravel::query]
pub struct CustomerLookupQuery {
    pub phone: Option<String>,
}

#[laravel::query]
pub struct OrderFilterQuery {
    pub q: Option<String>,
    pub status: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct AcceptOrderForm {
    pub change_price: Option<bool>,
    pub subtotal: Option<i32>,
    pub reason: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct RejectOrderForm {
    #[validate(max_length(255).message("Alasan maksimal 255 karakter."))]
    pub reason: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct SingleStatusForm {
    #[validate(required.message("Pilih status tujuan."))]
    pub status: String,
    pub from: Option<String>,
    pub code: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct BulkStatusForm {
    #[validate(required.message("Pilih minimal satu order."))]
    pub order_ids: Vec<u64>,
    #[validate(required.message("Pilih status tujuan."))]
    pub status: String,
}

#[laravel::input]
pub struct StaffPairForm {
    #[validate(required.message("Pilih minimal satu layanan untuk pasang ini."))]
    pub service_ids: Vec<u64>,
    #[validate(max_length(255).message("Catatan kondisi maksimal 255 karakter."))]
    pub condition_note: Option<String>,
    #[validate(
        image.message("File harus berupa gambar (JPG, PNG, GIF, atau WebP)."),
        max_kilobytes(5120).message("Ukuran gambar maksimal 5 MB.")
    )]
    pub photo: Option<UploadedFile>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct StaffOrderForm {
    #[validate(
        required.message("Isi nama pelanggan (2–100 karakter)."),
        min_length(2).message("Isi nama pelanggan (2–100 karakter)."),
        max_length(100).message("Isi nama pelanggan (2–100 karakter).")
    )]
    pub name: String,
    #[validate(
        required.message("Isi nomor WA pelanggan yang valid, misal 0812 3456 7890."),
        max_length(30).message("Isi nomor WA pelanggan yang valid, misal 0812 3456 7890.")
    )]
    pub phone: String,
    #[validate(max_length(500).message("Catatan maksimal 500 karakter."))]
    pub note: Option<String>,
    #[validate(max_length(40))]
    pub voucher_code: Option<String>,
    #[validate(required.message("Tambahkan minimal satu pasang sepatu."))]
    pub pairs: Vec<StaffPairForm>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct StaffVoucherPreviewInput {
    #[validate(required, max_length(40))]
    pub code: String,
    #[validate(required)]
    pub service_ids: Vec<Vec<u64>>,
    pub phone: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct OrderPhotoForm {
    #[validate(required)]
    pub item_id: u64,
    #[validate(required, one_of("before", "after"))]
    pub kind: String,
    #[validate(
        required.message("Pilih foto untuk diunggah."),
        image.message("File harus berupa gambar (JPG, PNG, GIF, atau WebP)."),
        max_kilobytes(5120).message("Ukuran gambar maksimal 5 MB.")
    )]
    pub photo: UploadedFile,
    #[serde(default)]
    pub share_allowed: bool,
    pub from: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
struct StageOptionView {
    key_str: &'static str,
    label: String,
}

#[derive(Clone, Debug, Serialize)]
struct OrderRowView {
    id: u64,
    code: String,
    track_token: String,
    status_key: &'static str,
    status_label: String,
    status_tone: &'static str,
    pay_status: &'static str,
    pay_status_label: &'static str,
    customer_name: String,
    customer_phone: String,
    customer_phone_display: String,
    delivery: &'static str,
    pickup_zone_name: Option<String>,
    pickup_address: Option<String>,
    pickup_tag_label: String,
    pickup_urgent: bool,
    pickup_slot_label: Option<String>,
    items_count: usize,
    items_summary: String,
    subtotal: i32,
    pickup_fee: i32,
    storage_fee: i32,
    discount: i32,
    total: i32,
    price_note: Option<String>,
    customer_note: Option<String>,
    est_days: i32,
    est_ready_label: Option<String>,
    deadline_label: Option<String>,
    deadline_overdue: bool,
    deadline_today: bool,
    created_at_label: String,
    waiting_age_label: String,
    wa_href: String,
    next_stage: Option<StageOptionView>,
    transitions: Vec<StageOptionView>,
    est_ready_iso: Option<String>,
    overdue: bool,
    urgency_kind: &'static str,
    urgency_label: String,
    pickup_schedule_label: Option<String>,
    pickup_date_short: Option<String>,
    items_brief: String,
    voucher_code: Option<String>,
    has_voucher: bool,
    done_at_label: String,
    lines: Vec<ItemLineView>,
}

#[derive(Clone, Debug, Serialize)]
struct StageChipView {
    key_str: &'static str,
    label: String,
    count: usize,
    active: bool,
}

#[derive(Clone, Debug, Serialize)]
struct ItemLineView {
    pair_no: i32,
    services_label: String,
    price: i32,
    condition_note: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
struct TabCountsView {
    active: u64,
    waiting: u64,
    closed: u64,
}

#[derive(Clone, Debug, Serialize)]
struct DetailPhotoView {
    id: u64,
    kind: &'static str,
    kind_label: &'static str,
    url: String,
}

#[derive(Clone, Debug, Serialize)]
struct DetailItemView {
    id: u64,
    pair_no: i32,
    price: i32,
    condition_note: Option<String>,
    services: Vec<crate::support::order_rules::ItemServiceSnapshot>,
    photos: Vec<DetailPhotoView>,
}

#[derive(Clone, Debug, Serialize)]
struct DetailLogView {
    id: u64,
    label: String,
    note: Option<String>,
    created_at_iso: String,
    created_at_label: String,
}

async fn load_tab_counts(scope: &ShopScope) -> laravel::Result<TabCountsView> {
    let active = Order::for_list(scope)
        .filter(Order::status.is_in(ACTIVE_STATUSES.to_vec()))
        .count()
        .await?;
    let waiting = Order::for_list(scope)
        .filter(Order::status.eq(OrderStatus::MenungguKonfirmasi))
        .count()
        .await?;
    let closed = Order::for_list(scope)
        .filter(Order::status.is_in(CLOSED_STATUSES.to_vec()))
        .count()
        .await?;

    Ok(TabCountsView {
        active,
        waiting,
        closed,
    })
}

fn format_phone_display(phone: &str) -> String {
    if let Some(rest) = phone.strip_prefix("62") {
        format!("0{rest}")
    } else {
        phone.to_owned()
    }
}

fn summarize_items(items: &[OrderItem]) -> String {
    if items.is_empty() {
        return "0 pasang".to_owned();
    }
    let mut parts: Vec<String> = Vec::new();
    for item in items.iter().take(2) {
        let names: Vec<&str> = item.services.iter().map(|s| s.name.as_str()).collect();
        if !names.is_empty() {
            parts.push(names.join(" + "));
        }
    }
    let extra = if items.len() > 2 {
        format!(" +{} pasang lain", items.len() - 2)
    } else {
        String::new()
    };
    if parts.is_empty() {
        format!("{} pasang", items.len())
    } else {
        format!("{} pasang ({}{})", items.len(), parts.join(", "), extra)
    }
}

fn waiting_age_label(created_at: Timestamp) -> String {
    let now: Timestamp = laravel::now().into();
    let secs = now.as_second().saturating_sub(created_at.as_second());
    if secs < 60 {
        return "Baru masuk".to_owned();
    }
    let mins = secs / 60;
    if mins < 60 {
        return format!("{mins} mnt lalu");
    }
    let hours = mins / 60;
    if hours < 24 {
        return format!("{hours} jam lalu");
    }
    format!("{} hari lalu", hours / 24)
}

fn build_row_view(
    order: &Order,
    stages: &[ResolvedStage],
    today: laravel::time::civil::Date,
    tz: &str,
    shop_slug: &str,
    shop_name: &str,
    wa_templates: &ManualTemplates,
) -> OrderRowView {
    let is_pickup = order.delivery == DeliveryKind::Pickup;
    let (pickup_tag_label, pickup_urgent) = if !is_pickup {
        ("Antar sendiri".to_owned(), false)
    } else if let Some(d) = order.pickup_date {
        if d < today {
            ("Pickup terlewat".to_owned(), true)
        } else if d == today {
            ("Pickup hari ini".to_owned(), true)
        } else if d == add_days(today, 1) {
            ("Pickup besok".to_owned(), false)
        } else {
            (format!("Pickup {}", format_date_short_id(d)), false)
        }
    } else {
        ("Pickup".to_owned(), false)
    };

    let (deadline_label, deadline_overdue, deadline_today) = if order.status.is_closed() {
        (order.est_ready_date.map(format_date_short_id), false, false)
    } else if let Some(d) = order.est_ready_date {
        if d < today {
            (
                Some(format!("Lewat deadline · {}", format_date_short_id(d))),
                true,
                false,
            )
        } else if d == today {
            (Some("Deadline hari ini".to_owned()), false, true)
        } else if d == add_days(today, 1) {
            (Some("Deadline besok".to_owned()), false, false)
        } else {
            (Some(format!("Est. {}", format_date_short_id(d))), false, false)
        }
    } else {
        (None, false, false)
    };

    let mut items: Vec<OrderItem> = order.items.iter().cloned().collect();
    items.sort_by_key(|i| i.pair_no);

    let next_stage = next_stage_for(stages, order.status, is_pickup).map(|s| StageOptionView {
        key_str: s.key_str,
        label: s.label,
    });
    let transitions = status_options(stages, order.status)
        .into_iter()
        .map(|s| StageOptionView {
            key_str: s.key_str,
            label: s.label,
        })
        .collect();

    let status_label = label_of(stages, order.status);
    let wa_items_summary = wa_summarize_items(&items);
    let notice_event = manual_notice_event_for_order(order.status, order.pay_status);
    let wa_href = build_manual_wa_link(
        &order.customer.phone,
        &CustomerNoticeInput {
            event: notice_event,
            shop_name,
            shop_slug,
            customer_name: &order.customer.name,
            order_code: &order.code,
            track_token: &order.track_token,
            items_summary: &wa_items_summary,
            total: order.total,
            pay_status: order.pay_status,
            est_ready_date: order.est_ready_date,
            include_stop_footer: false,
        },
        wa_templates,
    );

    // Same wording as Next estReadyState / itemsSummary.
    let (urgency_kind, urgency_label) = match order.est_ready_date {
        None => ("none", String::new()),
        Some(d) if d < today => {
            let days = d.until(today).map_or(1, |s| s.get_days()).max(1);
            ("overdue", format!("Lewat {days} hari"))
        }
        Some(d) if d == today => ("today", "Target hari ini".to_owned()),
        Some(d) => ("upcoming", format!("Est. {}", format_date_short_id(d))),
    };
    let pickup_schedule_label = order.pickup_date.filter(|_| is_pickup).map(|d| {
        let slot = order
            .pickup_slot
            .as_deref()
            .map(|s| format!(", {}", slot_label(s)))
            .unwrap_or_default();
        format!("Pickup {}{slot}", format_date_short_id(d))
    });
    let lines: Vec<ItemLineView> = items
        .iter()
        .map(|i| ItemLineView {
            pair_no: i.pair_no,
            services_label: i
                .services
                .iter()
                .map(|s| s.name.as_str())
                .collect::<Vec<_>>()
                .join(" + "),
            price: i.price,
            condition_note: i.condition_note.clone(),
        })
        .collect();
    let mut brief: Vec<(String, usize)> = Vec::new();
    for line in &lines {
        match brief.iter_mut().find(|(k, _)| *k == line.services_label) {
            Some((_, n)) => *n += 1,
            None => brief.push((line.services_label.clone(), 1)),
        }
    }
    let items_brief = brief
        .iter()
        .map(|(k, n)| format!("{n}× {k}"))
        .collect::<Vec<_>>()
        .join(", ");

    let pay_status_str = match order.pay_status {
        PayStatus::BelumBayar => "belum_bayar",
        PayStatus::MenungguVerifikasi => "menunggu_verifikasi",
        PayStatus::Lunas => "lunas",
    };

    OrderRowView {
        id: order.id,
        code: order.code.clone(),
        track_token: order.track_token.clone(),
        status_key: order.status.key(),
        status_label,
        status_tone: order.status.badge_tone(),
        pay_status: pay_status_str,
        pay_status_label: order.pay_status.label(),
        customer_name: order.customer.name.clone(),
        customer_phone: order.customer.phone.clone(),
        customer_phone_display: format_phone_display(&order.customer.phone),
        delivery: if is_pickup { "pickup" } else { "antar_sendiri" },
        pickup_zone_name: order.pickup_zone_name.clone(),
        pickup_address: order.pickup_address.clone(),
        pickup_tag_label,
        pickup_urgent,
        pickup_slot_label: order.pickup_slot.as_deref().map(slot_label),
        items_count: items.len(),
        items_summary: summarize_items(&items),
        subtotal: order.subtotal,
        pickup_fee: order.pickup_fee,
        storage_fee: order.storage_fee,
        discount: order.discount,
        total: order.total,
        price_note: order.price_note.clone(),
        customer_note: order.customer_note.clone(),
        est_days: order.est_days,
        est_ready_label: order.est_ready_date.map(format_date_short_id),
        deadline_label,
        deadline_overdue,
        deadline_today,
        created_at_label: format_datetime_tz(order.created_at, tz),
        waiting_age_label: waiting_age_label(order.created_at),
        wa_href,
        next_stage,
        transitions,
        est_ready_iso: order.est_ready_date.map(|d| d.to_string()),
        overdue: order.est_ready_date.is_some_and(|d| d < today),
        urgency_kind,
        urgency_label,
        pickup_schedule_label,
        pickup_date_short: order.pickup_date.map(format_date_short_id),
        items_brief,
        voucher_code: order.voucher_code.clone(),
        has_voucher: order.voucher_id.is_some(),
        done_at_label: format_datetime_tz(order.completed_at.unwrap_or(order.created_at), tz),
        lines,
    }
}

fn track_base_for(request: &Request, shop: &Shop) -> String {
    let config = laravel::config();
    let root_domain = &config.section::<JanjiyanConfig>().root_domain;
    shop_origin(&request.origin(), root_domain, &shop.slug)
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filter): Query<OrderFilterQuery>,
    request: Request,
) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_active(&user, session).await?;
    let wa_templates = ManualTemplates::load(&scope.shop).await?;
    dashboard::share_chrome(&request, &user, &scope, "orders").await?;
    head::merge(Head::new().title("Order aktif").robots(Robots::None));

    let stages = load_shop_stages(scope.shop_id).await?;
    let tabs = load_tab_counts(&scope).await?;
    let today = today_in(&scope.shop.timezone);

    let status_filter = filter
        .status
        .as_deref()
        .and_then(OrderStatus::parse)
        .filter(|s| ACTIVE_STATUSES.contains(s));

    let mut query = Order::for_list(&scope)
        .with(Order::customer)
        .with(Order::items)
        .filter(Order::status.is_in(ACTIVE_STATUSES.to_vec()))
        .order_by(Order::created_at.desc())
        .order_by(Order::id.desc())
        .limit(100);

    if let Some(s) = status_filter {
        query = query.filter(Order::status.eq(s));
    }

    let raw_orders = query.get().await?;
    let search_q = filter
        .q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase);

    let orders: Vec<OrderRowView> = raw_orders
        .iter()
        .map(|o| {
            build_row_view(
                o,
                &stages,
                today,
                &scope.shop.timezone,
                &scope.shop.slug,
                &scope.shop.name,
                &wa_templates,
            )
        })
        .filter(|row| {
            let Some(ref q) = search_q else {
                return true;
            };
            row.code.to_lowercase().contains(q)
                || row.customer_name.to_lowercase().contains(q)
                || row.customer_phone.contains(q)
                || row.customer_phone_display.contains(q)
                || row.items_summary.to_lowercase().contains(q)
        })
        .collect();

    let bulk_options: Vec<StageOptionView> = bulk_status_options(&stages)
        .into_iter()
        .map(|s| StageOptionView {
            key_str: s.key_str,
            label: s.label,
        })
        .collect();

    // Chips: active pipeline stages, plus any stage that still holds orders (Next activeStageTabs).
    let stage_filters: Vec<StageChipView> = stages
        .iter()
        .filter(|s| ACTIVE_STATUSES.contains(&s.key))
        .map(|s| StageChipView {
            key_str: s.key_str,
            label: s.label.clone(),
            count: orders.iter().filter(|o| o.status_key == s.key_str).count(),
            active: s.active,
        })
        .filter(|c| c.active || c.count > 0)
        .collect();
    let overdue_count = orders.iter().filter(|o| o.overdue).count();
    let default_bulk = bulk_options
        .iter()
        .find(|s| s.key_str == "dicuci")
        .or_else(|| {
            bulk_options
                .iter()
                .find(|s| s.key_str != "diterima" && s.key_str != "batal")
        })
        .or(bulk_options.first())
        .map_or("selesai", |s| s.key_str);

    Ok(view(
        "dashboard.orders.index",
        data! {
            active_tab => "aktif",
            tabs,
            orders,
            bulk_options,
            default_bulk,
            stage_filters,
            overdue_count,
            is_pro => scope.shop.is_pro(),
            filter_q => filter.q.unwrap_or_default(),
            filter_status => status_filter.map_or("", OrderStatus::key),
        },
    ))
}

pub async fn incoming(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_active(&user, session).await?;
    let wa_templates = ManualTemplates::load(&scope.shop).await?;
    dashboard::share_chrome(&request, &user, &scope, "incoming").await?;
    head::merge(Head::new().title("Order masuk").robots(Robots::None));

    let stages = load_shop_stages(scope.shop_id).await?;
    let tabs = load_tab_counts(&scope).await?;
    let today = today_in(&scope.shop.timezone);

    let raw_orders = Order::for_list(&scope)
        .with(Order::customer)
        .with(Order::items)
        .filter(Order::status.eq(OrderStatus::MenungguKonfirmasi))
        .order_by(Order::created_at.asc())
        .order_by(Order::id.asc())
        .limit(100)
        .get()
        .await?;

    let orders: Vec<OrderRowView> = raw_orders
        .iter()
        .map(|o| {
            build_row_view(
                o,
                &stages,
                today,
                &scope.shop.timezone,
                &scope.shop.slug,
                &scope.shop.name,
                &wa_templates,
            )
        })
        .collect();

    Ok(view(
        "dashboard.orders.incoming",
        data! {
            active_tab => "masuk",
            tabs,
            orders,
        },
    ))
}

pub async fn closed(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_active(&user, session).await?;
    let wa_templates = ManualTemplates::load(&scope.shop).await?;
    dashboard::share_chrome(&request, &user, &scope, "orders").await?;
    head::merge(Head::new().title("Order selesai").robots(Robots::None));

    let stages = load_shop_stages(scope.shop_id).await?;
    let tabs = load_tab_counts(&scope).await?;
    let today = today_in(&scope.shop.timezone);

    let raw_orders = Order::for_list(&scope)
        .with(Order::customer)
        .with(Order::items)
        .filter(Order::status.is_in(CLOSED_STATUSES.to_vec()))
        .order_by(Order::created_at.desc())
        .order_by(Order::id.desc())
        .limit(100)
        .get()
        .await?;

    let orders: Vec<OrderRowView> = raw_orders
        .iter()
        .map(|o| {
            build_row_view(
                o,
                &stages,
                today,
                &scope.shop.timezone,
                &scope.shop.slug,
                &scope.shop.name,
                &wa_templates,
            )
        })
        .collect();

    let closed_filters: Vec<StageChipView> = [OrderStatus::Selesai, OrderStatus::Ditolak, OrderStatus::Batal]
        .into_iter()
        .map(|st| StageChipView {
            key_str: st.key(),
            label: label_of(&stages, st),
            count: orders.iter().filter(|o| o.status_key == st.key()).count(),
            active: true,
        })
        .collect();

    Ok(view(
        "dashboard.orders.closed",
        data! {
            active_tab => "selesai",
            tabs,
            orders,
            closed_filters,
            is_pro => scope.shop.is_pro(),
        },
    ))
}

pub async fn accept(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
    Valid(form): Valid<AcceptOrderForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_active(&user, &session).await?;
    let order = Order::for_shop(&scope).filter(Order::id.eq(id)).first_or_fail().await?;
    user.authorize(OrderPolicy::manage, &order).await?;

    let adjustment = if form.change_price.unwrap_or(false) {
        let Some(subtotal) = form.subtotal.filter(|v| (0..=100_000_000).contains(v)) else {
            invalid!(subtotal => "Isi harga baru dalam rupiah.");
        };
        let reason = form.reason.as_deref().map(str::trim).unwrap_or("");
        let len = reason.chars().count();
        if !(3..=200).contains(&len) {
            invalid!(reason => "Tulis alasan perubahan harga (3–200 karakter).");
        }
        Some(PriceAdjustment {
            subtotal,
            reason: reason.to_owned(),
        })
    } else {
        None
    };

    if !orders::accept_order(&scope, order.id, adjustment).await? {
        return Ok(redirect!(incoming).with("error", "Order ini sudah diproses sebelumnya."));
    }

    let mut links = wa_toast_links(&scope, &[order.id], CustomerNoticeEvent::Diterima).await?;
    for link in &mut links {
        link.label = format!("Kirim WA {}", order.code);
    }
    links.push(ToastLink {
        label: "Lihat di Order aktif".to_owned(),
        href: "/order".to_owned(),
        external: false,
    });
    Ok(redirect!(incoming)
        .with(
            "status",
            format!("Order {} diterima dan dipindahkan ke Order aktif.", order.code),
        )
        .with("toast_links", links))
}

pub async fn reject(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
    Valid(form): Valid<RejectOrderForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_active(&user, &session).await?;
    let order = Order::for_shop(&scope).filter(Order::id.eq(id)).first_or_fail().await?;
    user.authorize(OrderPolicy::manage, &order).await?;

    let reason = form
        .reason
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);

    if !orders::reject_order(&scope, order.id, reason).await? {
        return Ok(redirect!(incoming).with("error", "Order ini sudah diproses sebelumnya."));
    }

    let customer = Customer::find_or_fail(order.customer_id).await?;
    let links = [ToastLink {
        label: format!("Chat {}", customer.name),
        href: format!("https://wa.me/{}", customer.phone),
        external: true,
    }];
    Ok(redirect!(incoming)
        .with("status", format!("Order {} ditolak.", order.code))
        .with("toast_links", links))
}

pub async fn update_status(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
    Valid(form): Valid<SingleStatusForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_active(&user, &session).await?;
    let order = Order::for_shop(&scope).filter(Order::id.eq(id)).first_or_fail().await?;
    user.authorize(OrderPolicy::manage, &order).await?;

    let Some(to_status) = OrderStatus::parse(&form.status) else {
        invalid!(status => "Status tujuan tidak valid.");
    };

    // Scan returns only to its own canonical code, never to an arbitrary path.
    if form.from.as_deref() == Some("scan") {
        let code = form
            .code
            .as_deref()
            .and_then(parse_item_qr_payload)
            .map(|p| {
                p.pair_no
                    .map_or(p.order_code.clone(), |n| build_item_qr_code(&p.order_code, n))
            })
            .unwrap_or_else(|| order.code.clone());
        let back = Redirect::to(format!("/scan?code={code}"));
        return match orders::update_order_statuses(&scope, &[order.id], to_status).await? {
            Ok(0) => Ok(back.with("status", "Status order tidak berubah.")),
            Ok(_) => Ok(back.with(
                "status",
                format!(
                    "Status {} dipindahkan ke {}.",
                    order.code,
                    label_of(&load_shop_stages(scope.shop_id).await?, to_status)
                ),
            )),
            Err(msg) => Ok(back.with("error", msg)),
        };
    }

    let back = if form.from.as_deref() == Some("detail") {
        redirect!(show, id = order.id)
    } else {
        redirect!(index)
    };
    match orders::update_order_statuses(&scope, &[order.id], to_status).await? {
        Ok(updated) => moved_redirect(back, &scope, &[order.id], to_status, updated).await,
        Err(msg) => Ok(back.with("error", msg)),
    }
}

#[derive(Serialize)]
pub struct ToastLink {
    pub label: String,
    pub href: String,
    pub external: bool,
}

fn notice_event_for_move(status: OrderStatus) -> Option<CustomerNoticeEvent> {
    match status {
        OrderStatus::Diterima => Some(CustomerNoticeEvent::Diterima),
        OrderStatus::SiapDiambil => Some(CustomerNoticeEvent::SiapDiambil),
        OrderStatus::Diantar => Some(CustomerNoticeEvent::Diantar),
        OrderStatus::Selesai => Some(CustomerNoticeEvent::Selesai),
        _ => None,
    }
}

fn order_wa_link(order: &Order, shop: &Shop, templates: &ManualTemplates, event: CustomerNoticeEvent) -> String {
    let mut items: Vec<OrderItem> = order.items.iter().cloned().collect();
    items.sort_by_key(|i| i.pair_no);
    build_manual_wa_link(
        &order.customer.phone,
        &CustomerNoticeInput {
            event,
            shop_name: &shop.name,
            shop_slug: &shop.slug,
            customer_name: &order.customer.name,
            order_code: &order.code,
            track_token: &order.track_token,
            items_summary: &wa_summarize_items(&items),
            total: order.total,
            pay_status: if event == CustomerNoticeEvent::Lunas {
                PayStatus::Lunas
            } else {
                order.pay_status
            },
            est_ready_date: order.est_ready_date,
            include_stop_footer: false,
        },
        templates,
    )
}

/// "Kirim WA" buttons for the toast after an action, one per order (Next toaster links).
pub async fn wa_toast_links(
    scope: &ShopScope,
    ids: &[u64],
    event: CustomerNoticeEvent,
) -> laravel::Result<Vec<ToastLink>> {
    let affected = Order::for_shop(scope)
        .with(Order::customer)
        .with(Order::items)
        .filter(Order::id.is_in(ids.to_vec()))
        .get()
        .await?;
    let templates = ManualTemplates::load(&scope.shop).await?;
    Ok(affected
        .iter()
        .map(|o| ToastLink {
            label: if affected.len() > 1 {
                format!("Kirim WA {}", o.code)
            } else {
                "Kirim WA".to_owned()
            },
            href: order_wa_link(o, &scope.shop, &templates, event),
            external: true,
        })
        .collect())
}

async fn moved_redirect(
    back: Redirect,
    scope: &ShopScope,
    ids: &[u64],
    to_status: OrderStatus,
    updated: usize,
) -> laravel::Result<Redirect> {
    let label = label_of(&load_shop_stages(scope.shop_id).await?, to_status);
    if updated == 0 {
        return Ok(back.with("status", format!("Order terpilih sudah berstatus {label}.")));
    }
    let back = back.with("status", format!("{updated} order dipindahkan ke {label}."));
    match notice_event_for_move(to_status) {
        Some(event) => Ok(back.with("toast_links", wa_toast_links(scope, ids, event).await?)),
        None => Ok(back),
    }
}

pub async fn bulk_status(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<BulkStatusForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_active(&user, &session).await?;
    let Some(to_status) = OrderStatus::parse(&form.status) else {
        invalid!(status => "Status tujuan tidak valid.");
    };

    let unique_ids: HashSet<u64> = form.order_ids.iter().copied().collect();
    if unique_ids.is_empty() {
        invalid!(order_ids => "Pilih minimal satu order.");
    }
    let id_vec: Vec<u64> = unique_ids.into_iter().collect();

    let owned_orders = Order::for_shop(&scope)
        .filter(Order::id.is_in(id_vec.clone()))
        .get()
        .await?;
    if owned_orders.len() != id_vec.len() {
        return Err(laravel::abort(404));
    }
    for o in &owned_orders {
        user.authorize(OrderPolicy::manage, o).await?;
    }

    match orders::update_order_statuses(&scope, &id_vec, to_status).await? {
        Ok(updated) => moved_redirect(redirect!(index), &scope, &id_vec, to_status, updated).await,
        Err(msg) => Ok(redirect!(index).with("error", msg)),
    }
}

pub async fn create_form(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_active(&user, session).await?;
    dashboard::share_chrome(&request, &user, &scope, "").await?;
    head::merge(Head::new().title("Input order").robots(Robots::None));

    let services = Service::query()
        .filter(Service::shop_id.eq(scope.shop_id) & Service::active.eq(true))
        .order_by(Service::sort_order.asc())
        .order_by(Service::id.asc())
        .get()
        .await?;

    Ok(view(
        "dashboard.orders.create",
        data! {
            services,
            quota_full => quota::scope_quota(&scope).await?.is_some_and(|q| q.full),
            free_order_limit => FREE_ORDER_LIMIT,
            vouchers_enabled => scope.shop.plan == Plan::Pro,
            max_pairs => MAX_PAIRS,
            is_owner => scope.is_owner(),
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<StaffOrderForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_active(&user, &session).await?;

    let branch = if let Some(bid) = scope.active_branch_id {
        scope.find_branch_or_fail(bid).await?
    } else {
        let Some(first) = Branch::for_shop(&scope).order_by(Branch::id.asc()).first().await? else {
            invalid!(form => "Cabang toko belum tersedia.");
        };
        first
    };

    let Some(normalized_phone) = normalize_whatsapp(&form.phone) else {
        invalid!(phone => "Isi nomor WA pelanggan yang valid, misal 0812 3456 7890.");
    };

    let services = Service::query()
        .filter(Service::shop_id.eq(scope.shop_id) & Service::active.eq(true))
        .get()
        .await?;

    let pair_inputs: Vec<PairInput> = form
        .pairs
        .iter()
        .map(|p| PairInput {
            service_ids: p.service_ids.clone(),
            condition_note: p.condition_note.clone(),
        })
        .collect();

    let priced = match price_pairs(&services, &pair_inputs) {
        Ok(p) => p,
        Err(msg) => invalid!(pairs => msg),
    };

    let mut before_photos: Vec<Option<String>> = Vec::with_capacity(form.pairs.len());
    for pair in &form.pairs {
        if let Some(ref file) = pair.photo {
            match uploads::save_uploaded_file(UploadKind::Order, file).await? {
                Ok(key) => before_photos.push(Some(key)),
                Err(err) => {
                    cleanup_uploaded(&before_photos).await;
                    invalid!(pairs => err.to_string());
                }
            }
        } else {
            before_photos.push(None);
        }
    }

    let voucher_code = form
        .voucher_code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);

    let customer_note = form
        .note
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);

    let created = match orders::create_staff_order(
        &scope,
        StaffOrderInput {
            priced,
            before_photos: before_photos.clone(),
            branch,
            customer_name: form.name,
            customer_phone: normalized_phone,
            customer_note,
            voucher_code,
        },
    )
    .await
    {
        Ok(res) => res,
        Err(err) => {
            cleanup_uploaded(&before_photos).await;
            return Err(err);
        }
    };

    match created {
        // Next shows the result card in place of the form, with "Input order lagi".
        Ok(order) => Ok(redirect!(create_form).with(
            "staff_order_done",
            StaffOrderDone {
                code: order.code,
                total: order.total,
                est_ready_label: order.est_ready_date.map(format_date_short_id).unwrap_or_default(),
            },
        )),
        Err(rejected) => {
            cleanup_uploaded(&before_photos).await;
            match rejected {
                OrderRejected::Voucher(msg) => invalid!(voucher_code => msg),
                OrderRejected::QuotaFull => invalid!(form => format!(
                    "Batas {FREE_ORDER_LIMIT} order bulan ini untuk cabang ini sudah tercapai. Upgrade ke Pro untuk order tanpa batas."
                )),
            }
        }
    }
}

#[derive(Serialize)]
struct StaffOrderDone {
    code: String,
    total: i32,
    est_ready_label: String,
}

async fn cleanup_uploaded(paths: &[Option<String>]) {
    for path in paths.iter().flatten() {
        let _ = uploads::delete_image(Some(path)).await;
    }
}

pub async fn preview_voucher(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<StaffVoucherPreviewInput>,
) -> laravel::Result<Json<serde_json::Value>> {
    let scope = ShopScope::resolve_active(&user, &session).await?;
    let services = Service::query()
        .filter(Service::shop_id.eq(scope.shop_id) & Service::active.eq(true))
        .get()
        .await?;

    let pair_inputs: Vec<PairInput> = form
        .service_ids
        .iter()
        .map(|ids| PairInput {
            service_ids: ids.clone(),
            condition_note: None,
        })
        .collect();

    let priced = match price_pairs(&services, &pair_inputs) {
        Ok(p) => p,
        Err(msg) => {
            return Ok(Json(serde_json::json!({
                "ok": false,
                "error": msg,
            })));
        }
    };

    let phone = form.phone.as_deref().and_then(normalize_whatsapp);
    match orders::preview_voucher(&scope.shop, &form.code, priced.subtotal, phone.as_deref()).await? {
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

pub async fn lookup_customer(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Query(query): Query<CustomerLookupQuery>,
) -> laravel::Result<Json<serde_json::Value>> {
    let scope = ShopScope::resolve_active(&user, &session).await?;
    let Some(normalized) = query.phone.as_deref().and_then(normalize_whatsapp) else {
        return Ok(Json(serde_json::json!({ "found": false })));
    };

    let customer = Customer::for_shop(&scope)
        .filter(Customer::phone.eq(&normalized))
        .first()
        .await?;

    match customer {
        Some(c) => Ok(Json(serde_json::json!({
            "found": true,
            "name": c.name,
            "phone": format_phone_display(&c.phone),
            "normalized_phone": c.phone,
        }))),
        None => Ok(Json(serde_json::json!({ "found": false }))),
    }
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    request: Request,
) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_active(&user, session).await?;
    let wa_templates = ManualTemplates::load(&scope.shop).await?;
    let order = Order::for_shop(&scope)
        .with(Order::customer)
        .with(Order::branch)
        .with(Order::items)
        .filter(Order::id.eq(id))
        .first_or_fail()
        .await?;
    user.authorize(OrderPolicy::view, &order).await?;

    dashboard::share_chrome(&request, &user, &scope, "").await?;
    head::merge(Head::new().title(format!("Order {}", order.code)).robots(Robots::None));

    let stages = load_shop_stages(scope.shop_id).await?;
    let today = today_in(&scope.shop.timezone);
    let track_base = track_base_for(&request, &scope.shop);
    let track_url = format!("{track_base}/t/{}", order.track_token);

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

    let mut photos_by_item: HashMap<u64, Vec<DetailPhotoView>> = HashMap::new();
    for p in photos {
        let kind_str = if p.kind == OrderPhotoKind::Before {
            "before"
        } else {
            "after"
        };
        let kind_label = if p.kind == OrderPhotoKind::Before {
            "Sebelum"
        } else {
            "Sesudah"
        };
        photos_by_item.entry(p.item_id).or_default().push(DetailPhotoView {
            id: p.id,
            kind: kind_str,
            kind_label,
            url: uploads::image_url(&p.path),
        });
    }

    let items: Vec<DetailItemView> = raw_items
        .into_iter()
        .map(|it| {
            let item_photos = photos_by_item.remove(&it.id).unwrap_or_default();
            DetailItemView {
                id: it.id,
                pair_no: it.pair_no,
                price: it.price,
                condition_note: it.condition_note,
                services: it.services.0,
                photos: item_photos,
            }
        })
        .collect();

    let raw_logs = OrderStatusLog::query()
        .filter(OrderStatusLog::order_id.eq(order.id))
        .order_by(OrderStatusLog::id.asc())
        .get()
        .await?;

    let logs: Vec<DetailLogView> = raw_logs
        .into_iter()
        .map(|l| DetailLogView {
            id: l.id,
            label: label_of(&stages, l.to_status),
            note: l.note,
            created_at_iso: l.created_at.to_string(),
            created_at_label: format_datetime_tz(l.created_at, &scope.shop.timezone),
        })
        .collect();

    let row = build_row_view(
        &order,
        &stages,
        today,
        &scope.shop.timezone,
        &scope.shop.slug,
        &scope.shop.name,
        &wa_templates,
    );

    Ok(view(
        "dashboard.orders.show",
        data! {
            order => row,
            branch_name => order.branch.name.clone(),
            track_url,
            items,
            logs,
            is_incoming => order.status == OrderStatus::MenungguKonfirmasi,
            is_closed => order.status.is_closed(),
        },
    ))
}

pub async fn store_photo(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
    Valid(form): Valid<OrderPhotoForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_active(&user, &session).await?;
    let order = Order::for_shop(&scope).filter(Order::id.eq(id)).first_or_fail().await?;
    user.authorize(OrderPolicy::manage, &order).await?;

    let Some(item) = OrderItem::query()
        .filter(
            OrderItem::shop_id.eq(scope.shop_id) & OrderItem::order_id.eq(order.id) & OrderItem::id.eq(form.item_id),
        )
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    let kind = if form.kind == "after" {
        OrderPhotoKind::After
    } else {
        OrderPhotoKind::Before
    };

    let key = match uploads::save_uploaded_file(UploadKind::Order, &form.photo).await? {
        Ok(key) => key,
        Err(err) => invalid!(photo => err.to_string()),
    };

    if kind == OrderPhotoKind::After {
        let back = if form.from.as_deref() == Some("foto") {
            Redirect::to(format!("/order/{}/foto", order.id))
        } else {
            redirect!(show, id = order.id)
        };
        return match order_photos::add_after_photo(&scope, order.id, item.id, key.clone(), form.share_allowed).await? {
            Ok(_) => Ok(back.with("status", "Foto sesudah diunggah.")),
            Err(msg) => {
                let _ = uploads::delete_image(Some(&key)).await;
                invalid!(photo => msg)
            }
        };
    }

    // Before photos stay one per pair: a new upload replaces the old one.
    if let Some(mut existing) = OrderPhoto::query()
        .filter(
            OrderPhoto::shop_id.eq(scope.shop_id)
                & OrderPhoto::order_id.eq(order.id)
                & OrderPhoto::item_id.eq(item.id)
                & OrderPhoto::kind.eq(kind),
        )
        .first()
        .await?
    {
        let old_key = existing.path.clone();
        update!(existing { path: key }).await?;
        let _ = uploads::delete_image(Some(&old_key)).await;
    } else {
        create!(OrderPhoto {
            shop: &scope.shop,
            order: &order,
            item: &item,
            kind,
            path: key,
            created_at: laravel::now(),
        })
        .await?;
    }

    Ok(redirect!(show, id = order.id).with("status", "Foto sepatu disimpan."))
}

pub async fn nota(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    request: Request,
) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_active(&user, session).await?;
    let order = Order::for_shop(&scope)
        .with(Order::customer)
        .with(Order::branch)
        .filter(Order::id.eq(id))
        .first_or_fail()
        .await?;
    user.authorize(OrderPolicy::view, &order).await?;

    let stages = load_shop_stages(scope.shop_id).await?;
    let items = OrderItem::query()
        .filter(OrderItem::order_id.eq(order.id))
        .order_by(OrderItem::pair_no.asc())
        .get()
        .await?;

    let receipt = build_receipt_data(&scope.shop, &order, &items, &stages, ReceiptAudience::Staff);

    head::merge(
        Head::new()
            .title(format!("Nota {} · {}", order.code, scope.shop.name))
            .robots(Robots::None),
    );

    Ok(view("receipt.show", receipt))
}
