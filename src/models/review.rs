use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::{Customer, Order, Shop};

#[model]
pub struct Review {
    pub id: u64,
    pub shop_id: u64,
    pub order_id: u64,
    pub customer_id: u64,
    pub rating: i32,
    pub comment: Option<String>,
    #[default]
    pub hidden: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Shop>,
    #[belongs_to]
    pub order: BelongsTo<Order>,
    #[belongs_to]
    pub customer: BelongsTo<Customer>,
}
