use laravel::auth::Authenticated;
use laravel::head::{self, Head, Robots};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use laravel::view::View;
use serde::Serialize;

use crate::actions::orders::{is_valid_voucher_code, normalize_voucher_code};
use crate::actions::vouchers::{self, VoucherInput};
use crate::http::handlers::dashboard;
use crate::models::{User, VoucherType};
use crate::support::format::{add_days, format_date_id, local_date, rupiah, shop_day_start};
use crate::support::segments::Segment;
use crate::support::tenant::ShopScope;

#[derive(Serialize)]
struct VoucherView {
    id: u64,
    code: String,
    summary: String,
    status: &'static str,
    usage: String,
    active: bool,
    deletable: bool,
}

pub async fn index(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_owner(&user, session).await?;
    dashboard::share_chrome(&request, &user, &scope, "vouchers").await?;
    head::merge(Head::new().title("Voucher").robots(Robots::None));

    if !scope.shop.is_pro() {
        return Ok(view("dashboard.vouchers.index", data! { pro => false }));
    }
    let tz = scope.shop.timezone.clone();
    let now: Timestamp = laravel::now().into();
    let rows: Vec<VoucherView> = vouchers::list(&scope)
        .await?
        .into_iter()
        .map(|r| {
            let v = &r.voucher;
            let expired = v.expires_at.is_some_and(|e| e <= now);
            let status = if !v.active {
                "Nonaktif"
            } else if expired {
                "Kedaluwarsa"
            } else if v.starts_at.is_some_and(|s| s > now) {
                "Belum mulai"
            } else {
                "Aktif"
            };
            let mut summary = match v.kind {
                VoucherType::Persen => format!("Potongan {}%", v.value),
                VoucherType::Nominal => format!("Potongan {}", rupiah(v.value.into())),
            };
            if let Some(label) = v.label.as_deref().filter(|l| !l.is_empty()) {
                summary.push_str(&format!(" · {label}"));
            }
            if v.min_spend > 0 {
                summary.push_str(&format!(" · min {}", rupiah(v.min_spend.into())));
            }
            // expires_at is the start of the next shop day; show the last valid day
            if let Some(e) = v.expires_at {
                summary.push_str(&format!(" · s.d. {}", format_date_id(add_days(local_date(e, &tz), -1))));
            }
            if let Some(seg) = v.segment.as_deref().and_then(Segment::parse) {
                summary.push_str(&format!(" · segmen {}", seg.label()));
            }
            if let Some(name) = &r.customer_name {
                summary.push_str(&format!(" · khusus {name}"));
            }
            VoucherView {
                id: v.id,
                code: v.code.clone(),
                summary,
                status,
                usage: match v.max_uses {
                    Some(max) => format!("dipakai {}/{max}", r.used),
                    None => format!("dipakai {}", r.used),
                },
                active: v.active,
                deletable: r.used == 0,
            }
        })
        .collect();

    Ok(view(
        "dashboard.vouchers.index",
        data! { pro => true, rows, segments => Segment::ALL.iter().map(|s| data! { key => s.key(), label => s.label() }).collect::<Vec<_>>() },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct VoucherForm {
    #[validate(max_length(40))]
    pub code: Option<String>,
    pub kind: Option<String>,
    pub value: Option<String>,
    pub min_spend: Option<String>,
    pub max_uses: Option<String>,
    pub max_uses_per_customer: Option<String>,
    pub starts_at: Option<String>,
    pub expires_at: Option<String>,
    pub segment: Option<String>,
}

fn int(raw: &Option<String>) -> Option<i64> {
    let digits: String = raw
        .as_deref()
        .unwrap_or("")
        .chars()
        .filter(char::is_ascii_digit)
        .take(12)
        .collect();
    digits.parse().ok()
}

fn date(raw: &Option<String>) -> Result<Option<Date>, ()> {
    match raw.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(None),
        Some(s) => s.parse::<Date>().map(Some).map_err(|_| ()),
    }
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<VoucherForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    let code = normalize_voucher_code(form.code.as_deref().unwrap_or(""));
    let kind = if form.kind.as_deref() == Some("persen") {
        VoucherType::Persen
    } else {
        VoucherType::Nominal
    };
    let value = int(&form.value).unwrap_or(0);
    let min_spend = int(&form.min_spend).unwrap_or(0);
    let max_uses = int(&form.max_uses);
    let per_customer = int(&form.max_uses_per_customer).unwrap_or(1);

    if !is_valid_voucher_code(&code) {
        invalid!(code => "3–30 huruf, angka, atau tanda hubung. Contoh: HEMAT10.");
    }
    let value_ok = match kind {
        VoucherType::Persen => (1..=100).contains(&value),
        VoucherType::Nominal => (1..=10_000_000).contains(&value),
    };
    if !value_ok {
        invalid!(value => if kind == VoucherType::Persen { "Isi persen 1 sampai 100." } else { "Isi nominal potongan." });
    }
    if min_spend > 100_000_000 {
        invalid!(min_spend => "Minimum belanja terlalu besar.");
    }
    if max_uses.is_some_and(|m| !(1..=1_000_000).contains(&m)) {
        invalid!(max_uses => "Kosongkan atau isi minimal 1.");
    }
    if !(1..=100).contains(&per_customer) {
        invalid!(max_uses_per_customer => "Isi 1 sampai 100.");
    }
    let Ok(start) = date(&form.starts_at) else {
        invalid!(starts_at => "Tanggal tidak valid.");
    };
    let Ok(end) = date(&form.expires_at) else {
        invalid!(expires_at => "Tanggal tidak valid.");
    };
    if let (Some(s), Some(e)) = (start, end)
        && e < s
    {
        invalid!(expires_at => "Tanggal berakhir harus setelah tanggal mulai.");
    }

    let tz = scope.shop.timezone.clone();
    let input = VoucherInput {
        code: code.clone(),
        kind,
        value: value as i32,
        min_spend: min_spend as i32,
        max_uses: max_uses.map(|m| m as i32),
        max_uses_per_customer: per_customer as i32,
        starts_at: start.map(|d| shop_day_start(d, &tz)),
        // valid through the whole end day in the shop's timezone
        expires_at: end.map(|d| shop_day_start(add_days(d, 1), &tz)),
        segment: form.segment.as_deref().and_then(Segment::parse),
    };
    match vouchers::create_voucher(&scope, input).await? {
        Ok(_) => Ok(redirect!(index).with("status", format!("Voucher {code} dibuat."))),
        Err(msg) => invalid!(code => msg),
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct ToggleForm {
    #[serde(default)]
    pub active: bool,
}

/// Sub-resource: the voucher's on/off switch.
pub async fn update_active(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
    Valid(form): Valid<ToggleForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    vouchers::set_active(&scope, id, form.active).await?;
    Ok(redirect!(index).with(
        "status",
        if form.active {
            "Voucher diaktifkan."
        } else {
            "Voucher dimatikan."
        },
    ))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    let msg = match vouchers::delete_voucher(&scope, id).await? {
        Ok(()) => "Voucher dihapus.",
        Err(msg) => msg,
    };
    Ok(redirect!(index).with("status", msg))
}
