use laravel::auth::{Access, policy};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Shop, ShopMember, ShopRole, User};
use crate::support::tenant::ShopScope;

#[model]
pub struct Service {
    pub id: u64,
    pub shop_id: u64,
    pub name: String,
    pub price: i32,
    pub est_days: i32,
    pub photo: Option<String>,
    #[default]
    pub active: bool,
    #[default]
    pub sort_order: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Shop>,
}

impl Service {
    pub fn for_shop(scope: &ShopScope) -> laravel::db::Builder<Self> {
        Self::query().filter(Self::shop_id.eq(scope.shop_id))
    }
}

pub struct ServicePolicy;

#[policy]
impl ServicePolicy {
    pub async fn view(user: &User, service: &Service) -> laravel::Result<Access> {
        let Some((shop, member)) = ShopMember::find_active_for_user(user.id, service.shop_id).await? else {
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

    pub async fn manage(user: &User, service: &Service) -> laravel::Result<Access> {
        let Some((shop, member)) = ShopMember::find_active_for_user(user.id, service.shop_id).await? else {
            return Ok(Access::deny_as_not_found());
        };

        if shop.is_suspended() {
            return Ok(Access::deny("Toko ini sedang ditangguhkan oleh Bebasuhan."));
        }

        if !member.is_owner() {
            return Ok(Access::deny("Hanya owner yang bisa mengelola layanan."));
        }

        Ok(Access::allow())
    }
}

#[factory(Service)]
pub struct ServiceFactory;

impl ServiceFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Service> {
        create!(Service {
            shop: Shop::factory(),
            name: format!("Cuci {}", fake.word()),
            price: 35_000,
            est_days: 3,
        })
    }
}
