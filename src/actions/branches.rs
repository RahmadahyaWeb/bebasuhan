use laravel::model::{create, update};
use serde_json::json;

use crate::actions::audit;
use crate::models::{Branch, Order};
use crate::support::shop_rules::normalize_whatsapp;
use crate::support::tenant::ShopScope;

pub struct BranchFields {
    pub name: String,
    pub address: Option<String>,
    pub whatsapp: Option<String>,
}

/// Field rules from the Next.js branch form; returns (field, message) on the first failure.
pub fn parse_fields(
    name: &str,
    address: Option<&str>,
    whatsapp: Option<&str>,
) -> Result<BranchFields, (&'static str, String)> {
    let name = name.trim().to_owned();
    if !(2..=100).contains(&name.chars().count()) {
        return Err(("name", "Nama cabang harus 2 sampai 100 karakter.".to_owned()));
    }
    let address = address.map(str::trim).filter(|a| !a.is_empty()).map(str::to_owned);
    if address.as_ref().is_some_and(|a| a.chars().count() > 300) {
        return Err(("address", "Alamat maksimal 300 karakter.".to_owned()));
    }
    let whatsapp = match whatsapp.map(str::trim).filter(|w| !w.is_empty()) {
        None => None,
        Some(raw) => match normalize_whatsapp(raw) {
            Some(wa) => Some(wa),
            None => {
                return Err((
                    "whatsapp",
                    "Nomor WhatsApp tidak valid. Contoh: 081234567890.".to_owned(),
                ));
            }
        },
    };
    Ok(BranchFields {
        name,
        address,
        whatsapp,
    })
}

pub async fn create_branch(scope: &ShopScope, fields: BranchFields) -> laravel::Result<Result<Branch, String>> {
    if !scope.shop.is_pro() && Branch::for_shop(scope).count().await? >= 1 {
        return Ok(Err(
            "Paket Gratis maksimal 1 cabang. Upgrade ke Pro untuk menambah cabang.".to_owned(),
        ));
    }
    let branch = create!(Branch {
        shop: &scope.shop,
        name: fields.name,
        address: fields.address,
        whatsapp: fields.whatsapp,
    })
    .await?;
    audit::record(
        scope,
        "branch.create",
        "branch",
        branch.id,
        Some(json!({ "name": branch.name })),
    )
    .await?;
    Ok(Ok(branch))
}

pub async fn update_branch(scope: &ShopScope, id: u64, fields: BranchFields) -> laravel::Result<bool> {
    let Some(mut branch) = Branch::for_shop(scope).filter(Branch::id.eq(id)).first().await? else {
        return Ok(false);
    };
    update!(branch {
        name: fields.name,
        address: fields.address,
        whatsapp: fields.whatsapp,
    })
    .await?;
    audit::record(
        scope,
        "branch.update",
        "branch",
        branch.id,
        Some(json!({ "name": branch.name })),
    )
    .await?;
    Ok(true)
}

pub async fn delete_branch(scope: &ShopScope, id: u64) -> laravel::Result<Result<(), String>> {
    let Some(branch) = Branch::for_shop(scope).filter(Branch::id.eq(id)).first().await? else {
        return Ok(Err("Cabang tidak ditemukan.".to_owned()));
    };
    if Branch::for_shop(scope).count().await? <= 1 {
        return Ok(Err("Toko wajib memiliki minimal 1 cabang.".to_owned()));
    }
    if Order::query()
        .filter(Order::shop_id.eq(scope.shop_id) & Order::branch_id.eq(branch.id))
        .exists()
        .await?
    {
        return Ok(Err("Cabang yang sudah memiliki order tidak bisa dihapus.".to_owned()));
    }
    let (branch_id, name) = (branch.id, branch.name.clone());
    branch.delete().await?;
    audit::record(
        scope,
        "branch.delete",
        "branch",
        branch_id,
        Some(json!({ "name": name })),
    )
    .await?;
    Ok(Ok(()))
}
