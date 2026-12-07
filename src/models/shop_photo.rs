use laravel::auth::{Access, policy};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Shop, ShopMember, ShopRole, User};
use crate::support::tenant::ShopScope;

pub const MAX_SHOP_PHOTOS: u64 = 24;

#[model]
pub struct ShopPhoto {
    pub id: u64,
    pub shop_id: u64,
    pub photo: String,
    pub caption: Option<String>,
    #[default]
    pub sort_order: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Shop>,
}

impl ShopPhoto {
    pub fn for_shop(scope: &ShopScope) -> laravel::db::Builder<Self> {
        Self::query().filter(Self::shop_id.eq(scope.shop_id))
    }
}

pub struct ShopPhotoPolicy;

#[policy]
impl ShopPhotoPolicy {
    pub async fn view(user: &User, photo: &ShopPhoto) -> laravel::Result<Access> {
        let Some((shop, member)) = ShopMember::find_active_for_user(user.id, photo.shop_id).await? else {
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

    pub async fn manage(user: &User, photo: &ShopPhoto) -> laravel::Result<Access> {
        let Some((shop, member)) = ShopMember::find_active_for_user(user.id, photo.shop_id).await? else {
            return Ok(Access::deny_as_not_found());
        };

        if shop.is_suspended() {
            return Ok(Access::deny("Toko ini sedang ditangguhkan oleh Bebasuhan."));
        }

        if !member.is_owner() {
            return Ok(Access::deny("Hanya owner yang bisa mengelola foto toko."));
        }

        Ok(Access::allow())
    }
}

#[factory(ShopPhoto)]
pub struct ShopPhotoFactory;

impl ShopPhotoFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ShopPhoto> {
        let path = format!("gallery/{}.webp", fake.unique().number::<u64>(100_000..=999_999));
        create!(ShopPhoto {
            shop: Shop::factory(),
            photo: path,
            caption: Some(fake.sentence()),
        })
    }
}
