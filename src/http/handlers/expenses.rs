use laravel::auth::Authenticated;
use laravel::head::{self, Head, Robots};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use laravel::view::View;
use serde::Serialize;

use crate::actions::expenses::{self, ExpenseInput, Period, month_range};
use crate::http::handlers::dashboard;
use crate::models::{ExpenseCategory, User};
use crate::support::format::{add_days, format_date_short_id, month_long_id, rupiah, today_in};
use crate::support::tenant::ShopScope;

#[laravel::query]
pub struct MonthQuery {
    pub bulan: Option<String>,
}

#[derive(Serialize)]
struct ExpenseView {
    id: u64,
    category: &'static str,
    category_label: &'static str,
    amount: i64,
    date: String,
    date_label: String,
    branch_id: u64,
    branch_name: String,
    note: String,
    confirm: String,
}

/// "2026-11", falling back to the shop's current month.
pub fn pick_month(raw: Option<&str>, today: Date) -> String {
    raw.filter(|m| month_range(m).is_some() && m.len() == 7)
        .map(str::to_owned)
        .unwrap_or_else(|| today.to_string()[..7].to_owned())
}

pub fn month_heading(month: &str) -> String {
    let (y, m) = month.split_once('-').unwrap_or(("", ""));
    format!("{} {y}", month_long_id(m.parse().unwrap_or(0)))
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<MonthQuery>,
    request: Request,
) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_owner(&user, session).await?;
    dashboard::share_chrome(&request, &user, &scope, "expenses").await?;
    head::merge(Head::new().title("Pengeluaran").robots(Robots::None));
    if !scope.shop.is_pro() {
        return Ok(view("dashboard.expenses.index", data! { pro => false }));
    }

    let today = today_in(&scope.shop.timezone);
    let month = pick_month(query.bulan.as_deref(), today);
    let (from, to) = month_range(&month).unwrap_or((today, today));
    let list = expenses::list(
        &scope,
        Period {
            from,
            to,
            branch_id: scope.active_branch_id,
        },
    )
    .await?;
    let spent_by_category: Vec<_> = expenses::by_category(&list.rows)
        .into_iter()
        .map(|(c, total)| data! { label => c.label(), total, width => (total * 100 / list.total.max(1)).max(2) })
        .collect();
    let count = list.rows.len();
    let prev_month = add_days(from, -1).to_string()[..7].to_owned();
    let next_month = (to <= today).then(|| to.to_string()[..7].to_owned());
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
    let branches: Vec<_> = branch_list
        .iter()
        .map(|b| data! { id => b.id, name => b.name.clone() })
        .collect();
    let rows: Vec<ExpenseView> = list
        .rows
        .into_iter()
        .map(|r| {
            let e = r.expense;
            let date_label = format_date_short_id(e.expense_date);
            ExpenseView {
                id: e.id,
                category: e.category.key(),
                category_label: e.category.label(),
                amount: e.amount.into(),
                confirm: format!(
                    "Hapus pengeluaran ini? {} {} pada {date_label} dihapus dari catatan.",
                    e.category.label(),
                    rupiah(e.amount.into())
                ),
                date: e.expense_date.to_string(),
                date_label,
                branch_id: e.branch_id,
                branch_name: r.branch_name,
                note: e.note.unwrap_or_default(),
            }
        })
        .collect();

    Ok(view(
        "dashboard.expenses.index",
        data! {
            pro => true,
            rows,
            total => list.total,
            count,
            spent_by_category,
            prev_month,
            next_month,
            month,
            heading => month_heading(&month),
            branch_caption,
            branches,
            default_branch_id => scope.active_branch_id,
            today => today.to_string(),
            categories => ExpenseCategory::ALL.iter().map(|c| data! { key => c.key(), label => c.label() }).collect::<Vec<_>>(),
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct ExpenseForm {
    pub category: Option<String>,
    pub amount: Option<String>,
    pub expense_date: Option<String>,
    pub branch_id: Option<u64>,
    #[validate(max_length(255).message("Catatan maksimal 255 karakter."))]
    pub note: Option<String>,
}

async fn parse(scope: &ShopScope, form: &ExpenseForm) -> laravel::Result<ExpenseInput> {
    let Some(category) = form.category.as_deref().and_then(ExpenseCategory::parse) else {
        invalid!(category => "Pilih kategori.");
    };
    let digits: String = form
        .amount
        .as_deref()
        .unwrap_or("")
        .chars()
        .filter(char::is_ascii_digit)
        .take(12)
        .collect();
    let amount = digits.parse::<i64>().ok().filter(|a| (1..=1_000_000_000).contains(a));
    let Some(amount) = amount else {
        invalid!(amount => "Isi nominal pengeluaran dalam rupiah.");
    };
    let today = today_in(&scope.shop.timezone);
    let date = form
        .expense_date
        .as_deref()
        .unwrap_or("")
        .trim()
        .parse::<Date>()
        .ok()
        .filter(|d| *d <= today);
    let Some(expense_date) = date else {
        invalid!(expense_date => "Isi tanggal pengeluaran yang valid.");
    };
    let branch_id = match form.branch_id {
        Some(id) => id,
        None => match scope.branches().await?.first() {
            Some(b) => b.id,
            None => invalid!(branch_id => "Cabang tidak ditemukan."),
        },
    };
    if scope.branches().await?.iter().all(|b| b.id != branch_id) {
        invalid!(branch_id => "Cabang tidak ditemukan.");
    }
    let note = form.note.as_deref().unwrap_or("").trim().to_owned();
    Ok(ExpenseInput {
        branch_id,
        category,
        amount: amount as i32,
        expense_date,
        note: (!note.is_empty()).then_some(note),
    })
}

fn back_to(input: &ExpenseInput) -> Redirect {
    Redirect::to(format!("/pengeluaran?bulan={}", &input.expense_date.to_string()[..7]))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<ExpenseForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    let input = parse(&scope, &form).await?;
    let back = back_to(&input);
    expenses::create_expense(&scope, input).await?;
    Ok(back.with("status", "Pengeluaran dicatat."))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
    Valid(form): Valid<ExpenseForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    let input = parse(&scope, &form).await?;
    let back = back_to(&input);
    expenses::update_expense(&scope, id, input).await?;
    Ok(back.with("status", "Perubahan disimpan."))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    expenses::delete_expense(&scope, id).await?;
    Ok(redirect!(index).with("status", "Pengeluaran dihapus."))
}
