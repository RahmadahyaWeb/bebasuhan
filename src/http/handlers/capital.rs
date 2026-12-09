use laravel::auth::Authenticated;
use laravel::head::{self, Head, Robots};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use laravel::view::View;
use serde::Serialize;

use crate::actions::capital::{self, CapitalInput};
use crate::actions::expenses::Period;
use crate::actions::reports;
use crate::http::handlers::dashboard;
use crate::models::User;
use crate::support::format::{add_days, format_date_short_id, rupiah, today_in};
use crate::support::tenant::ShopScope;

#[derive(Serialize)]
struct EntryView {
    id: u64,
    amount: i64,
    date: String,
    date_label: String,
    branch_id: u64,
    branch_name: String,
    note: String,
    first: bool,
    confirm: String,
}

pub async fn index(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_owner(&user, session).await?;
    dashboard::share_chrome(&request, &user, &scope, "capital").await?;
    head::merge(Head::new().title("Modal & saldo").robots(Robots::None));
    if !scope.shop.is_pro() {
        return Ok(view("dashboard.capital.index", data! { pro => false }));
    }

    let today = today_in(&scope.shop.timezone);
    let rows = capital::list(&scope, scope.active_branch_id).await?;
    // Counting from the oldest entry makes the flow's totals cover everything since the opening balance.
    // shortcut: loads every paid order since then; switch to SQL sums if this page gets slow for old shops.
    let start = rows.iter().map(|r| r.entry.entry_date).min().unwrap_or(today);
    let cash = reports::cash_flow(
        &scope,
        Period {
            from: start,
            to: add_days(today, 1),
            branch_id: scope.active_branch_id,
        },
    )
    .await?;
    let branch_list = scope.branches().await?;
    let branch_caption = match scope.active_branch_id {
        Some(id) => branch_list
            .iter()
            .find(|b| b.id == id)
            .map(|b| format!("Cabang {}", b.name))
            .unwrap_or_default(),
        None if branch_list.len() > 1 => "Semua cabang".to_owned(),
        None => String::new(),
    };
    // The oldest entry of each branch is its opening balance.
    let firsts: Vec<u64> = branch_list
        .iter()
        .filter_map(|b| {
            rows.iter()
                .filter(|r| r.entry.branch_id == b.id)
                .min_by_key(|r| (r.entry.entry_date, r.entry.id))
                .map(|r| r.entry.id)
        })
        .collect();
    let entries: Vec<EntryView> = rows
        .into_iter()
        .map(|r| {
            let e = r.entry;
            let date_label = format_date_short_id(e.entry_date);
            EntryView {
                id: e.id,
                amount: e.amount,
                confirm: format!(
                    "Hapus catatan modal {} pada {date_label}? Saldo kas di laporan ikut berubah.",
                    rupiah(e.amount)
                ),
                date: e.entry_date.to_string(),
                date_label,
                branch_id: e.branch_id,
                branch_name: r.branch_name,
                note: e.note.unwrap_or_default(),
                first: firsts.contains(&e.id),
            }
        })
        .collect();

    Ok(view(
        "dashboard.capital.index",
        data! {
            pro => true,
            tracked => cash.since.is_some(),
            balance => cash.closing(),
            capital_total => cash.capital,
            revenue => cash.revenue,
            expenses => cash.expenses,
            since => cash.since.map(format_date_short_id),
            untracked => cash.untracked,
            entries,
            branch_caption,
            branches => branch_list.iter().map(|b| data! { id => b.id, name => b.name.clone() }).collect::<Vec<_>>(),
            default_branch_id => scope.active_branch_id,
            today => today.to_string(),
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct CapitalForm {
    pub amount: Option<String>,
    pub entry_date: Option<String>,
    pub branch_id: Option<u64>,
    #[validate(max_length(255).message("Catatan maksimal 255 karakter."))]
    pub note: Option<String>,
}

async fn parse(scope: &ShopScope, form: &CapitalForm) -> laravel::Result<CapitalInput> {
    let digits: String = form
        .amount
        .as_deref()
        .unwrap_or("")
        .chars()
        .filter(char::is_ascii_digit)
        .take(14)
        .collect();
    let amount = digits
        .parse::<i64>()
        .ok()
        .filter(|a| (1..=1_000_000_000_000).contains(a));
    let Some(amount) = amount else {
        invalid!(amount => "Isi nominal modal dalam rupiah.");
    };
    let today = today_in(&scope.shop.timezone);
    let date = form
        .entry_date
        .as_deref()
        .unwrap_or("")
        .trim()
        .parse::<Date>()
        .ok()
        .filter(|d| *d <= today);
    let Some(entry_date) = date else {
        invalid!(entry_date => "Isi tanggal yang valid, paling lambat hari ini.");
    };
    let branches = scope.branches().await?;
    let branch_id = match form.branch_id {
        Some(id) => id,
        None => match branches.first() {
            Some(b) => b.id,
            None => invalid!(branch_id => "Cabang tidak ditemukan."),
        },
    };
    if branches.iter().all(|b| b.id != branch_id) {
        invalid!(branch_id => "Cabang tidak ditemukan.");
    }
    let note = form.note.as_deref().unwrap_or("").trim().to_owned();
    Ok(CapitalInput {
        branch_id,
        amount,
        entry_date,
        note: (!note.is_empty()).then_some(note),
    })
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<CapitalForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    let input = parse(&scope, &form).await?;
    capital::create_entry(&scope, input).await?;
    Ok(redirect!(index).with("status", "Modal dicatat."))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
    Valid(form): Valid<CapitalForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    let input = parse(&scope, &form).await?;
    capital::update_entry(&scope, id, input).await?;
    Ok(redirect!(index).with("status", "Perubahan disimpan."))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    capital::delete_entry(&scope, id).await?;
    Ok(redirect!(index).with("status", "Catatan modal dihapus."))
}
