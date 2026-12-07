use laravel::auth::{Access, policy};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Customer, Order, Shop, ShopMember, User};
use crate::support::tenant::ShopScope;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum VoucherType {
    Persen,
    Nominal,
}

#[model]
pub struct Voucher {
    pub id: u64,
    pub shop_id: u64,
    pub code: String,
    #[column("type")]
    pub kind: VoucherType,
    pub value: i32,
    #[default]
    pub min_spend: i32,
    pub max_uses: Option<i32>,
    #[default]
    pub max_uses_per_customer: i32,
    pub starts_at: Option<Timestamp>,
    pub expires_at: Option<Timestamp>,
    pub segment: Option<String>,
    pub customer_id: Option<u64>,
    pub label: Option<String>,
    #[default]
    pub active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Shop>,
}

impl Voucher {
    pub fn for_shop(scope: &ShopScope) -> laravel::db::Builder<Self> {
        Self::query().filter(Self::shop_id.eq(scope.shop_id))
    }
}

pub struct VoucherPolicy;

#[policy]
impl VoucherPolicy {
    pub async fn manage(user: &User, voucher: &Voucher) -> laravel::Result<Access> {
        let Some((shop, member)) = ShopMember::find_active_for_user(user.id, voucher.shop_id).await? else {
            return Ok(Access::deny_as_not_found());
        };
        if shop.is_suspended() {
            return Ok(Access::deny("Toko ini sedang ditangguhkan oleh Bebasuhan."));
        }
        if !member.is_owner() {
            return Ok(Access::deny("Hanya owner yang bisa mengelola voucher."));
        }
        Ok(Access::allow())
    }
}

#[factory(Voucher)]
pub struct VoucherFactory;

impl VoucherFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Voucher> {
        let code = format!("VCR{}", fake.unique().number::<u32>(1000..=9999));
        create!(Voucher {
            shop: Shop::factory(),
            code,
            kind: VoucherType::Nominal,
            value: 10_000,
        })
    }
}

#[model]
pub struct VoucherRedemption {
    pub id: u64,
    pub shop_id: u64,
    pub voucher_id: u64,
    pub order_id: u64,
    pub customer_id: u64,
    pub discount: i32,
    pub created_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Shop>,
    #[belongs_to]
    pub voucher: BelongsTo<Voucher>,
    #[belongs_to]
    pub order: BelongsTo<Order>,
    #[belongs_to]
    pub customer: BelongsTo<Customer>,
}
