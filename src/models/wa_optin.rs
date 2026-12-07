use laravel::auth::{Access, policy};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Order, Shop, ShopMember, ShopRole, User};
use crate::support::tenant::ShopScope;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum WaOptinStatus {
    Aktif,
    Berhenti,
}

#[model]
pub struct WaOptin {
    pub id: u64,
    pub shop_id: u64,
    pub phone: String,
    #[default]
    pub status: WaOptinStatus,
    pub source_order_id: Option<u64>,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Shop>,
    #[belongs_to(foreign_key = "source_order_id")]
    pub source_order: BelongsTo<Option<Order>>,
}

impl WaOptin {
    pub fn for_shop(scope: &ShopScope) -> laravel::db::Builder<Self> {
        Self::query().filter(Self::shop_id.eq(scope.shop_id))
    }
}

pub struct WaOptinPolicy;

#[policy]
impl WaOptinPolicy {
    pub async fn view(user: &User, optin: &WaOptin) -> laravel::Result<Access> {
        let Some((shop, member)) = ShopMember::find_active_for_user(user.id, optin.shop_id).await? else {
            return Ok(Access::deny_as_not_found());
        };
        if shop.is_suspended() {
            return Ok(Access::deny("Toko ini sedang ditangguhkan oleh Bebasuhan."));
        }
        if member.role == ShopRole::Staf && !shop.is_pro() {
            return Ok(Access::deny("Akun staf hanya aktif saat toko memakai paket Pro."));
        }
        Ok(Access::allow())
    }
}

#[factory(WaOptin)]
pub struct WaOptinFactory;

impl WaOptinFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<WaOptin> {
        let suffix = fake.unique().number::<u64>(10_000_000..=99_999_999);
        create!(WaOptin {
            shop: Shop::factory(),
            phone: format!("6281{suffix}"),
            status: WaOptinStatus::Aktif,
            updated_at: laravel::now(),
        })
    }

    pub fn stopped(self) -> Self {
        self.state(|o, _| o.status(WaOptinStatus::Berhenti))
    }
}
