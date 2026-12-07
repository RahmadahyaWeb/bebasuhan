use laravel::auth::{Access, policy};
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use crate::models::{Branch, Customer, OrderItem, OrderPhoto, OrderStatusLog, Shop, ShopMember, ShopRole, User};
use crate::support::order_code::{new_order_code, new_track_token};
use crate::support::order_status::OrderStatus;
use crate::support::tenant::ShopScope;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum OrderSource {
    Online,
    Toko,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PayStatus {
    BelumBayar,
    MenungguVerifikasi,
    Lunas,
}

impl PayStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::BelumBayar => "Belum bayar",
            Self::MenungguVerifikasi => "Menunggu verifikasi",
            Self::Lunas => "Lunas",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum DeliveryKind {
    AntarSendiri,
    Pickup,
}

#[model]
pub struct Order {
    pub id: u64,
    pub shop_id: u64,
    pub branch_id: u64,
    pub customer_id: u64,
    pub code: String,
    pub track_token: String,
    pub source: OrderSource,
    pub status: OrderStatus,
    #[default]
    pub pay_status: PayStatus,
    pub paid_at: Option<Timestamp>,
    pub delivery: DeliveryKind,
    pub pickup_address: Option<String>,
    pub pickup_zone_id: Option<u64>,
    pub pickup_zone_name: Option<String>,
    pub pickup_date: Option<Date>,
    pub pickup_slot: Option<String>,
    pub customer_note: Option<String>,
    pub subtotal: i32,
    #[default]
    pub pickup_fee: i32,
    #[default]
    pub storage_fee: i32,
    pub total: i32,
    pub price_note: Option<String>,
    #[default]
    pub est_days: i32,
    pub est_ready_date: Option<Date>,
    pub ready_at: Option<Timestamp>,
    #[default]
    pub pickup_reminders_sent: i32,
    pub completed_at: Option<Timestamp>,
    pub parent_order_id: Option<u64>,
    pub voucher_id: Option<u64>,
    pub voucher_code: Option<String>,
    #[default]
    pub discount: i32,
    pub created_by: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Shop>,
    #[belongs_to]
    pub branch: BelongsTo<Branch>,
    #[belongs_to]
    pub customer: BelongsTo<Customer>,
    #[has_many]
    pub items: HasMany<OrderItem>,
    #[has_many]
    pub status_logs: HasMany<OrderStatusLog>,
    #[has_many]
    pub photos: HasMany<OrderPhoto>,
}

impl Order {
    pub fn for_shop(scope: &ShopScope) -> laravel::db::Builder<Self> {
        let query = Self::query().filter(Self::shop_id.eq(scope.shop_id));
        if let Some(branch_id) = scope.effective_branch_id(None) {
            query.filter(Self::branch_id.eq(branch_id))
        } else {
            query
        }
    }

    /// Lists and counts honour the dashboard branch switcher; id lookups use `for_shop` so deep links never 404.
    pub fn for_list(scope: &ShopScope) -> laravel::db::Builder<Self> {
        match scope.active_branch_id {
            Some(branch_id) => Self::query().filter(Self::shop_id.eq(scope.shop_id) & Self::branch_id.eq(branch_id)),
            None => Self::for_shop(scope),
        }
    }
}

pub struct OrderPolicy;

#[policy]
impl OrderPolicy {
    pub async fn view(user: &User, order: &Order) -> laravel::Result<Access> {
        let Some((shop, member)) = ShopMember::find_active_for_user(user.id, order.shop_id).await? else {
            return Ok(Access::deny_as_not_found());
        };
        if shop.is_suspended() {
            return Ok(Access::deny("Toko ini sedang ditangguhkan oleh Bebasuhan."));
        }
        if member.role == ShopRole::Staf {
            if !shop.is_pro() {
                return Ok(Access::deny("Akun staf hanya aktif saat toko memakai paket Pro."));
            }
            if let Some(branch_id) = member.branch_id
                && order.branch_id != branch_id
            {
                return Ok(Access::deny_as_not_found());
            }
        }
        Ok(Access::allow())
    }

    pub async fn manage(user: &User, order: &Order) -> laravel::Result<Access> {
        Self::view(user, order).await
    }
}

#[factory(Order)]
pub struct OrderFactory;

impl OrderFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Order> {
        create!(Order {
            shop: Shop::factory(),
            branch: Branch::factory(),
            customer: Customer::factory(),
            code: new_order_code("BSH"),
            track_token: new_track_token(),
            source: OrderSource::Toko,
            status: OrderStatus::Diterima,
            delivery: DeliveryKind::AntarSendiri,
            subtotal: 30_000,
            total: 30_000,
        })
    }
}
