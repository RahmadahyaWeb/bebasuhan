use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::{Customer, Shop};

#[model]
pub struct CustomerTag {
    pub id: u64,
    pub shop_id: u64,
    pub customer_id: u64,
    pub tag: String,
    pub created_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Shop>,
    #[belongs_to]
    pub customer: BelongsTo<Customer>,
}
