use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Order, OrderItem, Shop};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum OrderPhotoKind {
    Before,
    After,
}

#[model]
pub struct OrderPhoto {
    pub id: u64,
    pub shop_id: u64,
    pub order_id: u64,
    pub item_id: u64,
    pub kind: OrderPhotoKind,
    pub path: String,
    #[default]
    pub share_allowed: bool,
    pub created_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Shop>,
    #[belongs_to]
    pub order: BelongsTo<Order>,
    #[belongs_to(foreign_key = "item_id")]
    pub item: BelongsTo<OrderItem>,
}
