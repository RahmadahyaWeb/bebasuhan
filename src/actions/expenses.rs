use std::collections::HashMap;

use laravel::db;
use laravel::model::{create, update};
use laravel::time::civil::Date;

use crate::actions::audit;
use crate::models::{Branch, Expense, ExpenseCategory};
use crate::support::tenant::ShopScope;

/// `[from, to)` in shop-local dates plus the dashboard branch filter (`None` = all branches).
#[derive(Clone, Copy, Debug)]
pub struct Period {
    pub from: Date,
    pub to: Date,
    pub branch_id: Option<u64>,
}

/// "2026-11" → [2026-11-01, 2026-12-01)
pub fn month_range(month: &str) -> Option<(Date, Date)> {
    let (y, m) = month.split_once('-')?;
    let (y, m): (i16, i8) = (y.parse().ok()?, m.parse().ok()?);
    let start = Date::new(y, m, 1).ok()?;
    let next = if m == 12 {
        Date::new(y + 1, 1, 1)
    } else {
        Date::new(y, m + 1, 1)
    }
    .ok()?;
    Some((start, next))
}

pub struct ExpenseRow {
    pub expense: Expense,
    pub branch_name: String,
}

pub struct ExpenseList {
    pub rows: Vec<ExpenseRow>,
    pub total: i64,
}

pub async fn list(scope: &ShopScope, period: Period) -> laravel::Result<ExpenseList> {
    scope.require_owner()?;
    let mut query = Expense::for_shop(scope)
        .with(Expense::branch)
        .filter(Expense::expense_date.ge(period.from) & Expense::expense_date.lt(period.to));
    if let Some(branch_id) = period.branch_id {
        query = query.filter(Expense::branch_id.eq(branch_id));
    }
    let expenses = query
        .order_by(Expense::expense_date.desc())
        .order_by(Expense::id.desc())
        .get()
        .await?;
    let total = expenses.iter().map(|e| i64::from(e.amount)).sum();
    Ok(ExpenseList {
        rows: expenses
            .into_iter()
            .map(|e| ExpenseRow {
                branch_name: e.branch.name.clone(),
                expense: e,
            })
            .collect(),
        total,
    })
}

pub struct ExpenseSums {
    pub total: i64,
    pub by_branch: HashMap<u64, i64>,
    pub by_day: HashMap<Date, i64>,
    /// Non-zero categories, largest first.
    pub by_category: Vec<(ExpenseCategory, i64)>,
}

pub async fn sums(scope: &ShopScope, period: Period) -> laravel::Result<ExpenseSums> {
    let list = list(scope, period).await?;
    let mut sums = ExpenseSums {
        total: list.total,
        by_branch: HashMap::new(),
        by_day: HashMap::new(),
        by_category: Vec::new(),
    };
    for r in &list.rows {
        *sums.by_branch.entry(r.expense.branch_id).or_default() += i64::from(r.expense.amount);
        *sums.by_day.entry(r.expense.expense_date).or_default() += i64::from(r.expense.amount);
    }
    sums.by_category = by_category(&list.rows);
    Ok(sums)
}

/// Non-zero category totals, largest first.
pub fn by_category(rows: &[ExpenseRow]) -> Vec<(ExpenseCategory, i64)> {
    let mut totals: Vec<(ExpenseCategory, i64)> = ExpenseCategory::ALL
        .into_iter()
        .map(|c| {
            let total = rows
                .iter()
                .filter(|r| r.expense.category == c)
                .map(|r| i64::from(r.expense.amount))
                .sum();
            (c, total)
        })
        .filter(|(_, total)| *total > 0)
        .collect();
    totals.sort_by_key(|c| std::cmp::Reverse(c.1));
    totals
}

pub struct ExpenseInput {
    pub branch_id: u64,
    pub category: ExpenseCategory,
    pub amount: i32,
    pub expense_date: Date,
    pub note: Option<String>,
}

fn require_pro(scope: &ShopScope) -> laravel::Result<()> {
    scope.require_owner()?;
    if scope.shop.is_pro() {
        Ok(())
    } else {
        Err(laravel::abort(403))
    }
}

fn audit_meta(input: &ExpenseInput) -> serde_json::Value {
    serde_json::json!({ "category": input.category.key(), "amount": input.amount, "date": input.expense_date.to_string() })
}

pub async fn create_expense(scope: &ShopScope, input: ExpenseInput) -> laravel::Result<u64> {
    require_pro(scope)?;
    let branch: Branch = scope.find_branch_or_fail(input.branch_id).await?;
    db::transaction(async |_| {
        let expense = create!(Expense {
            shop: &scope.shop,
            branch: &branch,
            category: input.category,
            amount: input.amount,
            expense_date: input.expense_date,
            note: input.note.clone(),
            created_by: Some(scope.user_id),
            created_at: laravel::now(),
        })
        .await?;
        audit::record(scope, "expense.create", "expense", expense.id, Some(audit_meta(&input))).await?;
        Ok(expense.id)
    })
    .await
}

pub async fn update_expense(scope: &ShopScope, id: u64, input: ExpenseInput) -> laravel::Result<()> {
    require_pro(scope)?;
    scope.find_branch_or_fail(input.branch_id).await?;
    db::transaction(async |_| {
        let mut expense = Expense::for_shop(scope)
            .filter(Expense::id.eq(id))
            .lock_for_update()
            .first_or_fail()
            .await?;
        update!(expense {
            branch_id: input.branch_id,
            category: input.category,
            amount: input.amount,
            expense_date: input.expense_date,
            note: input.note.clone(),
        })
        .await?;
        audit::record(scope, "expense.update", "expense", id, Some(audit_meta(&input))).await?;
        Ok(())
    })
    .await
}

pub async fn delete_expense(scope: &ShopScope, id: u64) -> laravel::Result<()> {
    scope.require_owner()?;
    db::transaction(async |_| {
        let expense = Expense::for_shop(scope)
            .filter(Expense::id.eq(id))
            .first_or_fail()
            .await?;
        let meta = serde_json::json!({ "amount": expense.amount, "category": expense.category.key() });
        expense.delete().await?;
        audit::record(scope, "expense.delete", "expense", id, Some(meta)).await?;
        Ok(())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn month_range_rolls_over_december() {
        let (a, b) = month_range("2026-12").unwrap();
        assert_eq!(
            (a.to_string(), b.to_string()),
            ("2026-12-01".into(), "2027-01-01".into())
        );
        assert!(month_range("2026-13").is_none());
        assert!(month_range("x").is_none());
    }
}
