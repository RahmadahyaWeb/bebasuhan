use laravel::db;
use laravel::model::create;
use laravel::time::Timestamp;

use crate::actions::audit;
use crate::models::{Customer, Voucher, VoucherRedemption, VoucherType};
use crate::support::order_status::OrderStatus;
use crate::support::segments::Segment;
use crate::support::tenant::ShopScope;

pub struct VoucherRow {
    pub voucher: Voucher,
    pub customer_name: Option<String>,
    /// Redemptions on orders that are still alive: cancelling or rejecting returns the quota.
    pub used: i64,
}

pub async fn list(scope: &ShopScope) -> laravel::Result<Vec<VoucherRow>> {
    scope.require_owner()?;
    let mut vouchers = Voucher::for_shop(scope).get().await?;
    vouchers.sort_by(|a, b| {
        b.active
            .cmp(&a.active)
            .then(b.created_at.cmp(&a.created_at))
            .then(b.id.cmp(&a.id))
    });
    let redemptions = VoucherRedemption::query()
        .with(VoucherRedemption::order)
        .filter(VoucherRedemption::shop_id.eq(scope.shop_id))
        .get()
        .await?;
    let customers = Customer::for_shop(scope)
        .filter(Customer::id.is_in(vouchers.iter().filter_map(|v| v.customer_id).collect::<Vec<_>>()))
        .get()
        .await?;
    Ok(vouchers
        .into_iter()
        .map(|v| VoucherRow {
            used: redemptions
                .iter()
                .filter(|r| {
                    r.voucher_id == v.id && !matches!(r.order.status, OrderStatus::Batal | OrderStatus::Ditolak)
                })
                .count() as i64,
            customer_name: v
                .customer_id
                .and_then(|cid| customers.iter().find(|c| c.id == cid).map(|c| c.name.clone())),
            voucher: v,
        })
        .collect())
}

pub struct VoucherInput {
    pub code: String,
    pub kind: VoucherType,
    pub value: i32,
    pub min_spend: i32,
    pub max_uses: Option<i32>,
    pub max_uses_per_customer: i32,
    pub starts_at: Option<Timestamp>,
    pub expires_at: Option<Timestamp>,
    pub segment: Option<Segment>,
}

pub async fn create_voucher(scope: &ShopScope, input: VoucherInput) -> laravel::Result<Result<Voucher, &'static str>> {
    scope.require_owner()?;
    if !scope.shop.is_pro() {
        return Err(laravel::abort(403));
    }
    db::transaction(async |_| {
        let created = create!(Voucher {
            shop: &scope.shop,
            code: input.code.clone(),
            kind: input.kind,
            value: input.value,
            min_spend: input.min_spend,
            max_uses: input.max_uses,
            max_uses_per_customer: input.max_uses_per_customer,
            starts_at: input.starts_at,
            expires_at: input.expires_at,
            segment: input.segment.map(|s| s.key().to_owned()),
            active: true,
        })
        .await;
        let voucher = match created {
            Ok(v) => v,
            Err(err) if db::is_unique_violation(&err) => return Ok(Err("Kode ini sudah dipakai voucher lain.")),
            Err(err) => return Err(err),
        };
        audit::record(
            scope,
            "voucher.create",
            "voucher",
            voucher.id,
            Some(serde_json::json!({ "code": voucher.code })),
        )
        .await?;
        Ok(Ok(voucher))
    })
    .await
}

pub async fn set_active(scope: &ShopScope, id: u64, active: bool) -> laravel::Result<()> {
    scope.require_owner()?;
    let voucher = Voucher::for_shop(scope)
        .filter(Voucher::id.eq(id))
        .first_or_fail()
        .await?;
    Voucher::for_shop(scope)
        .filter(Voucher::id.eq(voucher.id))
        .update()
        .active(active)
        .await?;
    audit::record(
        scope,
        "voucher.update",
        "voucher",
        voucher.id,
        Some(serde_json::json!({ "active": active })),
    )
    .await?;
    Ok(())
}

/// Used vouchers stay (orders point at them); only unused ones can be deleted.
pub async fn delete_voucher(scope: &ShopScope, id: u64) -> laravel::Result<Result<(), &'static str>> {
    scope.require_owner()?;
    let voucher = Voucher::for_shop(scope)
        .filter(Voucher::id.eq(id))
        .first_or_fail()
        .await?;
    if VoucherRedemption::query()
        .filter(VoucherRedemption::voucher_id.eq(voucher.id))
        .exists()
        .await?
    {
        return Ok(Err("Voucher yang sudah dipakai tidak bisa dihapus. Matikan saja."));
    }
    let (vid, code) = (voucher.id, voucher.code.clone());
    voucher.delete().await?;
    audit::record(
        scope,
        "voucher.delete",
        "voucher",
        vid,
        Some(serde_json::json!({ "code": code })),
    )
    .await?;
    Ok(Ok(()))
}
