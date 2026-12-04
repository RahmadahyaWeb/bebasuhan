use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Order, Shop};
use crate::support::tenant::ShopScope;

pub const MAX_WARRANTY_DAYS: i32 = 90;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum WarrantyClaimStatus {
    Baru,
    Diproses,
    Selesai,
}

#[model]
pub struct WarrantyClaim {
    pub id: u64,
    pub shop_id: u64,
    pub source_order_id: u64,
    pub warranty_order_id: u64,
    pub item_id: Option<u64>,
    pub reason: String,
    pub photo_path: Option<String>,
    #[default]
    pub status: WarrantyClaimStatus,
    pub created_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Shop>,
    #[belongs_to(foreign_key = "source_order_id")]
    pub source_order: BelongsTo<Order>,
    #[belongs_to(foreign_key = "warranty_order_id")]
    pub warranty_order: BelongsTo<Order>,
}

impl WarrantyClaim {
    pub fn for_shop(scope: &ShopScope) -> laravel::db::Builder<Self> {
        Self::query().filter(Self::shop_id.eq(scope.shop_id))
    }
}

#[factory(WarrantyClaim)]
pub struct WarrantyClaimFactory;

impl WarrantyClaimFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<WarrantyClaim> {
        create!(WarrantyClaim {
            shop: Shop::factory(),
            source_order: Order::factory(),
            warranty_order: Order::factory(),
            reason: "Sol masih kotor",
            created_at: laravel::now(),
        })
    }
}
