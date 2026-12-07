use laravel::auth::{Access, policy};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Shop, ShopMember, ShopRole, User};
use crate::support::tenant::ShopScope;

#[model]
pub struct GalleryPhoto {
    pub id: u64,
    pub shop_id: u64,
    pub before_photo: String,
    pub after_photo: String,
    pub caption: Option<String>,
    #[default]
    pub sort_order: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Shop>,
}

impl GalleryPhoto {
    pub fn for_shop(scope: &ShopScope) -> laravel::db::Builder<Self> {
        Self::query().filter(Self::shop_id.eq(scope.shop_id))
    }
}

pub struct GalleryPhotoPolicy;

#[policy]
impl GalleryPhotoPolicy {
    pub async fn view(user: &User, photo: &GalleryPhoto) -> laravel::Result<Access> {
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

    pub async fn manage(user: &User, photo: &GalleryPhoto) -> laravel::Result<Access> {
        let Some((shop, member)) = ShopMember::find_active_for_user(user.id, photo.shop_id).await? else {
            return Ok(Access::deny_as_not_found());
        };

        if shop.is_suspended() {
            return Ok(Access::deny("Toko ini sedang ditangguhkan oleh Bebasuhan."));
        }

        if !member.is_owner() {
            return Ok(Access::deny("Hanya owner yang bisa mengelola galeri."));
        }

        Ok(Access::allow())
    }
}

#[factory(GalleryPhoto)]
pub struct GalleryPhotoFactory;

impl GalleryPhotoFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<GalleryPhoto> {
        let id1: String = format!("gallery/{}.webp", fake.unique().number::<u64>(100_000..=999_999));
        let id2: String = format!("gallery/{}.webp", fake.unique().number::<u64>(100_000..=999_999));
        create!(GalleryPhoto {
            shop: Shop::factory(),
            before_photo: id1,
            after_photo: id2,
            caption: Some(fake.sentence()),
        })
    }
}
