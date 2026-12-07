use laravel::auth::{Access, policy};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Shop, ShopMember, ShopRole, User};
use crate::support::tenant::ShopScope;

#[model]
pub struct PickupZone {
    pub id: u64,
    pub shop_id: u64,
    pub name: String,
    pub fee: i32,
    #[default]
    pub active: bool,
    #[default]
    pub sort_order: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Shop>,
}

impl PickupZone {
    pub fn for_shop(scope: &ShopScope) -> laravel::db::Builder<Self> {
        Self::query().filter(Self::shop_id.eq(scope.shop_id))
    }

    pub fn active_for_shop(shop_id: u64) -> laravel::db::Builder<Self> {
        Self::query()
            .filter(Self::shop_id.eq(shop_id) & Self::active.eq(true))
            .order_by(Self::sort_order.asc())
            .order_by(Self::id.asc())
    }
}

pub struct PickupZonePolicy;

#[policy]
impl PickupZonePolicy {
    pub async fn view(user: &User, zone: &PickupZone) -> laravel::Result<Access> {
        let Some((shop, member)) = ShopMember::find_active_for_user(user.id, zone.shop_id).await? else {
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

    pub async fn manage(user: &User, zone: &PickupZone) -> laravel::Result<Access> {
        let Some((shop, member)) = ShopMember::find_active_for_user(user.id, zone.shop_id).await? else {
            return Ok(Access::deny_as_not_found());
        };

        if shop.is_suspended() {
            return Ok(Access::deny("Toko ini sedang ditangguhkan oleh Bebasuhan."));
        }

        if !member.is_owner() {
            return Ok(Access::deny("Hanya owner yang bisa mengelola zona pickup."));
        }

        Ok(Access::allow())
    }
}

#[factory(PickupZone)]
pub struct PickupZoneFactory;

impl PickupZoneFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<PickupZone> {
        create!(PickupZone {
            shop: Shop::factory(),
            name: format!("Zona {}", fake.word()),
            fee: 10_000,
        })
    }
}
