use laravel::auth::{Access, policy};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Shop, ShopMember, ShopRole, User};
use crate::support::tenant::ShopScope;

#[model]
pub struct Branch {
    pub id: u64,
    pub shop_id: u64,
    pub name: String,
    pub address: Option<String>,
    pub whatsapp: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Shop>,
}

impl Branch {
    pub fn for_shop(scope: &ShopScope) -> laravel::db::Builder<Self> {
        Self::query().filter(Self::shop_id.eq(scope.shop_id))
    }
}

pub struct BranchPolicy;

#[policy]
impl BranchPolicy {
    pub async fn view(user: &User, branch: &Branch) -> laravel::Result<Access> {
        let Some((shop, member)) = ShopMember::find_active_for_user(user.id, branch.shop_id).await? else {
            return Ok(Access::deny_as_not_found());
        };

        if shop.is_suspended() {
            return Ok(Access::deny("Toko ini sedang ditangguhkan oleh Bebasuhan."));
        }

        if member.role == ShopRole::Staf && !shop.is_pro() {
            return Ok(Access::deny("Akun staf hanya aktif saat toko memakai paket Pro."));
        }

        if member.role == ShopRole::Staf && member.branch_id.is_some_and(|locked_id| locked_id != branch.id) {
            return Ok(Access::deny_as_not_found());
        }

        Ok(Access::allow())
    }

    pub async fn update(user: &User, branch: &Branch) -> laravel::Result<Access> {
        let Some((shop, member)) = ShopMember::find_active_for_user(user.id, branch.shop_id).await? else {
            return Ok(Access::deny_as_not_found());
        };

        if shop.is_suspended() {
            return Ok(Access::deny("Toko ini sedang ditangguhkan oleh Bebasuhan."));
        }

        if !member.is_owner() {
            return Ok(Access::deny("Hanya owner yang bisa mengubah cabang."));
        }

        Ok(Access::allow())
    }

    pub async fn delete(user: &User, branch: &Branch) -> laravel::Result<Access> {
        Self::update(user, branch).await
    }
}

#[factory(Branch)]
pub struct BranchFactory;

impl BranchFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Branch> {
        create!(Branch {
            shop: Shop::factory(),
            name: format!("Cabang {}", fake.city()),
            address: Some(fake.street_address()),
            whatsapp: Some("6281234567890".to_owned()),
        })
    }
}
