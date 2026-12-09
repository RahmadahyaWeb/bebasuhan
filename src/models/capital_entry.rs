use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
use laravel::time::civil::Date;

use crate::models::{Branch, Shop};
use crate::support::tenant::ShopScope;

/// Cash the owner puts into a branch: the first entry is its opening balance (modal awal).
#[model]
pub struct CapitalEntry {
    pub id: u64,
    pub shop_id: u64,
    pub branch_id: u64,
    pub amount: i64,
    pub entry_date: Date,
    pub note: Option<String>,
    pub created_by: Option<u64>,
    pub created_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Shop>,
    #[belongs_to]
    pub branch: BelongsTo<Branch>,
}

impl CapitalEntry {
    pub fn for_shop(scope: &ShopScope) -> laravel::db::Builder<Self> {
        Self::query().filter(Self::shop_id.eq(scope.shop_id))
    }
}
