use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::Shop;

/// Per-shop override for manual `wa.me` notices (PRD C5). `template = None` means system default.
#[model]
pub struct ShopWaTemplate {
    pub id: u64,
    pub shop_id: u64,
    pub event: String,
    pub template: Option<String>,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Shop>,
}
