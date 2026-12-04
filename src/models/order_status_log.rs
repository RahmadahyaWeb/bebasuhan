use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::{Order, Shop, User};
use crate::support::order_status::OrderStatus;

#[model]
pub struct OrderStatusLog {
    pub id: u64,
    pub shop_id: u64,
    pub order_id: u64,
    pub from_status: Option<OrderStatus>,
    pub to_status: OrderStatus,
    pub note: Option<String>,
    pub user_id: Option<u64>,
    pub created_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Shop>,
    #[belongs_to]
    pub order: BelongsTo<Order>,
    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
}
