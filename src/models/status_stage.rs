use laravel::auth::{Access, policy};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Shop, ShopMember, ShopRole, User};
use crate::support::tenant::ShopScope;

#[model]
pub struct StatusStage {
    pub id: u64,
    pub shop_id: u64,
    pub stage_key: String,
    pub label: Option<String>,
    #[default]
    pub active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Shop>,
}

impl StatusStage {
    pub fn for_shop(scope: &ShopScope) -> laravel::db::Builder<Self> {
        Self::query().filter(Self::shop_id.eq(scope.shop_id))
    }
}

pub struct StatusStagePolicy;

#[policy]
impl StatusStagePolicy {
    pub async fn view(user: &User, stage: &StatusStage) -> laravel::Result<Access> {
        let Some((shop, member)) = ShopMember::find_active_for_user(user.id, stage.shop_id).await? else {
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

    pub async fn manage(user: &User, stage: &StatusStage) -> laravel::Result<Access> {
        let Some((shop, member)) = ShopMember::find_active_for_user(user.id, stage.shop_id).await? else {
            return Ok(Access::deny_as_not_found());
        };

        if shop.is_suspended() {
            return Ok(Access::deny("Toko ini sedang ditangguhkan oleh Bebasuhan."));
        }

        if !member.is_owner() {
            return Ok(Access::deny("Hanya owner yang bisa mengatur tahap status."));
        }

        Ok(Access::allow())
    }
}

#[factory(StatusStage)]
pub struct StatusStageFactory;

impl StatusStageFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<StatusStage> {
        create!(StatusStage {
            shop: Shop::factory(),
            stage_key: "dicuci",
            label: Some("Sedang dicuci".to_owned()),
        })
    }
}
