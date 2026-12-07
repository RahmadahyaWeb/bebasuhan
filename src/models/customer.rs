use laravel::auth::{Access, policy};
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use laravel::time::civil::Date;

use crate::models::{Order, Shop, ShopMember, ShopRole, User};
use crate::support::tenant::ShopScope;

#[model]
pub struct Customer {
    pub id: u64,
    pub shop_id: u64,
    pub name: String,
    pub phone: String,
    pub note: Option<String>,
    pub anonymized_at: Option<Timestamp>,
    pub birth_date: Option<Date>,
    #[default]
    pub promo_opt_out: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Shop>,
    #[has_many]
    pub orders: HasMany<Order>,
}

impl Customer {
    pub fn for_shop(scope: &ShopScope) -> laravel::db::Builder<Self> {
        Self::query().filter(Self::shop_id.eq(scope.shop_id))
    }
}

pub struct CustomerPolicy;

#[policy]
impl CustomerPolicy {
    pub async fn view(user: &User, customer: &Customer) -> laravel::Result<Access> {
        let Some((shop, member)) = ShopMember::find_active_for_user(user.id, customer.shop_id).await? else {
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

#[factory(Customer)]
pub struct CustomerFactory;

impl CustomerFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Customer> {
        let suffix = fake.unique().number::<u64>(10_000_000..=99_999_999);
        create!(Customer {
            shop: Shop::factory(),
            name: fake.name(),
            phone: format!("6281{suffix}"),
        })
    }
}
