use laravel::auth::Authenticated;
use laravel::head::{self, Head, Robots};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use laravel::view::View;
use serde::Serialize;

use crate::actions::{customers, loyalty};
use crate::http::handlers::dashboard;
use crate::models::{Customer, Order, OrderItem, User, WaOptin, WaOptinStatus};
use crate::support::format::{format_date_id, format_datetime_tz, local_date, today_in};
use crate::support::order_status::{label_of, load_shop_stages};
use crate::support::segments::{Segment, parse_tags};
use crate::support::tenant::ShopScope;
use crate::support::wa_templates::{shop_track_url, wa_me_link};

#[laravel::query]
pub struct CustomerQuery {
    pub q: Option<String>,
    pub segmen: Option<String>,
    pub tag: Option<String>,
}

#[derive(Serialize)]
struct RowView {
    id: u64,
    name: String,
    phone: String,
    anonymized: bool,
    opt_in: bool,
    stamps: i32,
    segments: String,
    paid_total: i64,
    order_count: i64,
    last_order: Option<String>,
}

#[derive(Serialize)]
struct Pill {
    label: String,
    href: String,
    on: bool,
}

fn list_href(q: &str, segmen: Option<&str>, tag: Option<&str>) -> String {
    let mut parts = Vec::new();
    if !q.is_empty() {
        parts.push(format!("q={}", crate::support::wa_templates::urlencoded(q)));
    }
    if let Some(s) = segmen {
        parts.push(format!("segmen={s}"));
    }
    if let Some(t) = tag {
        parts.push(format!("tag={}", crate::support::wa_templates::urlencoded(t)));
    }
    if parts.is_empty() {
        "/pelanggan".into()
    } else {
        format!("/pelanggan?{}", parts.join("&"))
    }
}

fn segment_text(segments: &[Segment]) -> String {
    segments.iter().map(|s| s.label()).collect::<Vec<_>>().join(" · ")
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<CustomerQuery>,
    request: Request,
) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_active(&user, session).await?;
    dashboard::share_chrome(&request, &user, &scope, "customers").await?;
    head::merge(Head::new().title("Pelanggan").robots(Robots::None));

    let pro = scope.shop.is_pro();
    let q: String = query.q.as_deref().unwrap_or("").trim().chars().take(60).collect();
    let tags = if pro {
        customers::shop_tags(scope.shop_id).await?
    } else {
        Vec::new()
    };
    let segment = if pro {
        query.segmen.as_deref().and_then(Segment::parse)
    } else {
        None
    };
    let tag = tags.iter().find(|t| query.tag.as_deref() == Some(t.as_str())).cloned();

    let all = customers::customer_stats_for_shop(scope.shop_id).await?;
    let rows: Vec<RowView> = customers::filter_customers(all, &q, segment, tag.as_deref())
        .into_iter()
        .map(|c| RowView {
            id: c.id,
            phone: c.phone,
            anonymized: c.anonymized,
            opt_in: c.opt_in == Some(WaOptinStatus::Aktif),
            stamps: if pro { c.stamps } else { 0 },
            segments: if pro { segment_text(&c.segments) } else { String::new() },
            paid_total: c.paid_total,
            order_count: c.order_count,
            last_order: c
                .last_order_at
                .map(|t| format_date_id(local_date(t, &scope.shop.timezone))),
            name: c.name,
        })
        .collect();

    let mut pills = vec![Pill {
        label: "Semua".into(),
        href: list_href(&q, None, None),
        on: segment.is_none() && tag.is_none(),
    }];
    for s in Segment::ALL {
        let on = segment == Some(s);
        pills.push(Pill {
            label: s.label().into(),
            href: list_href(&q, (!on).then_some(s.key()), tag.as_deref()),
            on,
        });
    }
    for t in &tags {
        let on = tag.as_deref() == Some(t.as_str());
        pills.push(Pill {
            label: format!("#{t}"),
            href: list_href(&q, segment.map(|s| s.key()), (!on).then_some(t.as_str())),
            on,
        });
    }

    let filtered = !q.is_empty() || segment.is_some() || tag.is_some();
    Ok(view(
        "dashboard.customers.index",
        data! {
            rows,
            pills,
            q,
            pro,
            filtered,
            segment => segment.map(|s| s.key()),
            tag,
        },
    ))
}

#[derive(Serialize)]
struct OrderRow {
    id: u64,
    code: String,
    created: String,
    pairs: usize,
    warranty: bool,
    status_label: String,
    status_tone: &'static str,
    total: i64,
    pay_label: &'static str,
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    request: Request,
) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_active(&user, session).await?;
    let customer = Customer::for_shop(&scope)
        .filter(Customer::id.eq(id))
        .first_or_fail()
        .await?;
    dashboard::share_chrome(&request, &user, &scope, "customers").await?;
    head::merge(Head::new().title("Detail pelanggan").robots(Robots::None));

    let tz = scope.shop.timezone.clone();
    let pro = scope.shop.is_pro();
    let stats = customers::customer_stats_for_shop(scope.shop_id)
        .await?
        .into_iter()
        .find(|c| c.id == customer.id);
    let stages = load_shop_stages(scope.shop_id).await?;
    let orders = Order::query()
        .filter(Order::shop_id.eq(scope.shop_id) & Order::customer_id.eq(customer.id))
        .order_by(Order::created_at.desc())
        .order_by(Order::id.desc())
        .get()
        .await?;
    let items = OrderItem::query()
        .filter(
            OrderItem::shop_id.eq(scope.shop_id)
                & OrderItem::order_id.is_in(orders.iter().map(|o| o.id).collect::<Vec<_>>()),
        )
        .get()
        .await?;
    let order_rows: Vec<OrderRow> = orders
        .iter()
        .map(|o| OrderRow {
            id: o.id,
            code: o.code.clone(),
            created: format_datetime_tz(o.created_at, &tz),
            pairs: items.iter().filter(|i| i.order_id == o.id).count(),
            warranty: o.parent_order_id.is_some(),
            status_label: label_of(&stages, o.status),
            status_tone: o.status.badge_tone(),
            total: o.total.into(),
            pay_label: o.pay_status.label(),
        })
        .collect();
    let opt_in = if customer.anonymized_at.is_none() {
        WaOptin::for_shop(&scope)
            .filter(WaOptin::phone.eq(&customer.phone))
            .first()
            .await?
            .map(|o| o.status)
    } else {
        None
    };
    let opt_in_text = match opt_in {
        Some(WaOptinStatus::Aktif) => "Notif WA otomatis aktif",
        Some(_) => "Berhenti dari notif WA",
        None => "Belum aktifkan notif WA",
    };
    let stamps = if pro && customer.anonymized_at.is_none() {
        loyalty::customer_summary(scope.shop_id, customer.id).await?
    } else {
        None
    };
    let rewards = match stamps {
        Some(_) => loyalty::customer_card(&scope.shop, customer.id)
            .await?
            .map(|card| card.rewards)
            .unwrap_or_default(),
        None => Vec::new(),
    };
    let track_url = orders.first().map(|o| shop_track_url(&scope.shop.slug, &o.track_token));
    let reward_rows: Vec<_> = rewards
        .iter()
        .map(|r| {
            let text = reward_wa_text(&customer.name, &scope.shop.name, r, track_url.as_deref());
            data! {
                code => r.code.clone(),
                value_label => r.value_label.clone(),
                expires_label => r.expires_label.clone(),
                wa_href => wa_me_link(&customer.phone, Some(&text)),
            }
        })
        .collect();

    let stats = stats.unwrap_or_else(|| unreachable_row(&customer));
    Ok(view(
        "dashboard.customers.show",
        data! {
            customer => data! {
                id => customer.id,
                name => customer.name.clone(),
                phone => customer.phone.clone(),
                anonymized => customer.anonymized_at.is_some(),
                anonymized_on => customer.anonymized_at.map(|t| format_date_id(local_date(t, &tz))),
                note => customer.note.clone().unwrap_or_default(),
                birth_date => customer.birth_date.map(|d| d.to_string()).unwrap_or_default(),
                promo_opt_out => customer.promo_opt_out,
            },
            opt_in_text,
            pro,
            is_owner => scope.is_owner(),
            paid_total => stats.paid_total,
            order_count => stats.order_count,
            last_order => stats.last_order_at.map(|t| format_date_id(local_date(t, &tz))),
            segments => stats.segments.iter().map(|s| s.label()).collect::<Vec<_>>().join(", "),
            tags => stats.tags.join(", "),
            stamps => stamps.map(|s| data! { stamps => s.stamps, target => s.target, stop_full => s.stop_full }),
            rewards => reward_rows,
            orders => order_rows,
        },
    ))
}

fn reward_wa_text(customer: &str, shop: &str, reward: &loyalty::RewardView, track_url: Option<&str>) -> String {
    let mut lines = vec![
        format!("Halo Kak {customer}, ini dari {shop}."),
        format!("Selamat, Kakak dapat hadiah kartu stempel: {}.", reward.value_label),
        format!("Kode voucher: {}", reward.code),
    ];
    lines.push(match &reward.expires_label {
        Some(until) => format!("Berlaku sampai {until}. Masukkan kode ini di kolom voucher saat order berikutnya."),
        None => "Masukkan kode ini di kolom voucher saat order berikutnya.".to_owned(),
    });
    if let Some(url) = track_url {
        lines.push(format!("Lihat kartu stempel: {url}"));
    }
    lines.join("\n")
}

// The row always exists for a shop's own customer; this only keeps the page alive on a race with a delete.
fn unreachable_row(c: &Customer) -> customers::CustomerRow {
    customers::CustomerRow {
        id: c.id,
        name: c.name.clone(),
        phone: c.phone.clone(),
        anonymized: c.anonymized_at.is_some(),
        promo_opt_out: c.promo_opt_out,
        birth_date: c.birth_date,
        order_count: 0,
        recent_orders: 0,
        paid_total: 0,
        last_order_at: None,
        opt_in: None,
        segments: Vec::new(),
        tags: Vec::new(),
        stamps: 0,
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct ProfileForm {
    #[validate(max_length(300).message("Tag terlalu panjang."))]
    pub tags: Option<String>,
    #[validate(max_length(500).message("Catatan maksimal 500 karakter."))]
    pub note: Option<String>,
    pub birth_date: Option<String>,
    #[serde(default)]
    pub promo_opt_out: bool,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
    Valid(form): Valid<ProfileForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_active(&user, &session).await?;
    let note = form.note.as_deref().unwrap_or("").trim().to_owned();
    let birth = form.birth_date.as_deref().unwrap_or("").trim();
    let birth_date = if birth.is_empty() {
        None
    } else {
        match birth.parse::<Date>() {
            Ok(d) if d <= today_in("Asia/Jakarta") && d >= Date::constant(1900, 1, 1) => Some(d),
            _ => invalid!(birth_date => "Tanggal lahir tidak valid."),
        }
    };
    let saved = customers::update_profile(
        &scope,
        id,
        customers::ProfileInput {
            note: (!note.is_empty()).then_some(note),
            birth_date,
            promo_opt_out: form.promo_opt_out,
            tags: parse_tags(form.tags.as_deref().unwrap_or("")),
        },
    )
    .await?;
    if !saved {
        return Err(laravel::abort(404));
    }
    Ok(Redirect::to(format!("/pelanggan/{id}")).with("status", "Profil pelanggan disimpan."))
}

/// UU PDP erase request. Owner only (route group).
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    match customers::anonymize_customer(&scope, id).await? {
        Ok(_) => Ok(Redirect::to(format!("/pelanggan/{id}")).with("status", "Data pribadi pelanggan dihapus.")),
        Err("Pelanggan tidak ditemukan.") => Err(laravel::abort(404)),
        Err(msg) => Ok(Redirect::to(format!("/pelanggan/{id}")).with("status", msg)),
    }
}
