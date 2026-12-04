use laravel::db::Json;
use laravel::model::{BelongsTo, HasMany, model};
use laravel::time::Timestamp;

use crate::models::{Order, OrderPhoto, Shop};
use crate::support::order_rules::ItemServiceSnapshot;

#[model]
pub struct OrderItem {
    pub id: u64,
    pub shop_id: u64,
    pub order_id: u64,
    pub pair_no: i32,
    pub services: Json<Vec<ItemServiceSnapshot>>,
    pub price: i32,
    pub condition_note: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Shop>,
    #[belongs_to]
    pub order: BelongsTo<Order>,
    #[has_many(foreign_key = "item_id")]
    pub photos: HasMany<OrderPhoto>,
}
