use laravel::db;
use laravel::model::{create, update};
use laravel::time::civil::Date;

use crate::actions::audit;
use crate::models::{Branch, CapitalEntry};
use crate::support::tenant::ShopScope;

pub struct CapitalRow {
    pub entry: CapitalEntry,
    pub branch_name: String,
}

/// Every entry of the shop (or one branch), newest first. A shop records only a handful.
pub async fn list(scope: &ShopScope, branch_id: Option<u64>) -> laravel::Result<Vec<CapitalRow>> {
    scope.require_owner()?;
    let mut query = CapitalEntry::for_shop(scope).with(CapitalEntry::branch);
    if let Some(branch_id) = branch_id {
        query = query.filter(CapitalEntry::branch_id.eq(branch_id));
    }
    Ok(query
        .order_by(CapitalEntry::entry_date.desc())
        .order_by(CapitalEntry::id.desc())
        .get()
        .await?
        .into_iter()
        .map(|e| CapitalRow {
            branch_name: e.branch.name.clone(),
            entry: e,
        })
        .collect())
}

pub struct CapitalInput {
    pub branch_id: u64,
    pub amount: i64,
    pub entry_date: Date,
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

fn audit_meta(input: &CapitalInput) -> serde_json::Value {
    serde_json::json!({ "branch_id": input.branch_id, "amount": input.amount, "date": input.entry_date.to_string() })
}

pub async fn create_entry(scope: &ShopScope, input: CapitalInput) -> laravel::Result<u64> {
    require_pro(scope)?;
    let branch: Branch = scope.find_branch_or_fail(input.branch_id).await?;
    db::transaction(async |_| {
        let entry = create!(CapitalEntry {
            shop: &scope.shop,
            branch: &branch,
            amount: input.amount,
            entry_date: input.entry_date,
            note: input.note.clone(),
            created_by: Some(scope.user_id),
            created_at: laravel::now(),
        })
        .await?;
        audit::record(
            scope,
            "capital.create",
            "capital_entry",
            entry.id,
            Some(audit_meta(&input)),
        )
        .await?;
        Ok(entry.id)
    })
    .await
}

pub async fn update_entry(scope: &ShopScope, id: u64, input: CapitalInput) -> laravel::Result<()> {
    require_pro(scope)?;
    scope.find_branch_or_fail(input.branch_id).await?;
    db::transaction(async |_| {
        let mut entry = CapitalEntry::for_shop(scope)
            .filter(CapitalEntry::id.eq(id))
            .lock_for_update()
            .first_or_fail()
            .await?;
        update!(entry {
            branch_id: input.branch_id,
            amount: input.amount,
            entry_date: input.entry_date,
            note: input.note.clone(),
        })
        .await?;
        audit::record(scope, "capital.update", "capital_entry", id, Some(audit_meta(&input))).await?;
        Ok(())
    })
    .await
}

pub async fn delete_entry(scope: &ShopScope, id: u64) -> laravel::Result<()> {
    scope.require_owner()?;
    db::transaction(async |_| {
        let entry = CapitalEntry::for_shop(scope)
            .filter(CapitalEntry::id.eq(id))
            .first_or_fail()
            .await?;
        let meta = serde_json::json!({ "branch_id": entry.branch_id, "amount": entry.amount });
        entry.delete().await?;
        audit::record(scope, "capital.delete", "capital_entry", id, Some(meta)).await?;
        Ok(())
    })
    .await
}
