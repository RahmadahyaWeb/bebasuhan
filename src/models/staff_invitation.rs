use laravel::auth::{Access, policy};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::{Timestamp, ToSpan};

use crate::models::{Branch, Shop, ShopMember, User};
use crate::support::tenant::ShopScope;

pub const STAFF_INVITE_TTL_DAYS: i64 = 7;

#[model]
pub struct StaffInvitation {
    pub id: u64,
    pub shop_id: u64,
    pub branch_id: Option<u64>,
    pub email: String,
    pub token: String,
    pub invited_by: Option<u64>,
    pub expires_at: Timestamp,
    pub accepted_at: Option<Timestamp>,
    pub created_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Shop>,
    #[belongs_to]
    pub branch: BelongsTo<Option<Branch>>,
    #[belongs_to(foreign_key = "invited_by")]
    pub inviter: BelongsTo<Option<User>>,
}

impl StaffInvitation {
    pub fn for_shop(scope: &ShopScope) -> laravel::db::Builder<Self> {
        Self::query().filter(Self::shop_id.eq(scope.shop_id))
    }

    pub fn is_expired(&self) -> bool {
        self.expires_at <= laravel::now().timestamp()
    }
}

pub struct StaffInvitationPolicy;

#[policy]
impl StaffInvitationPolicy {
    pub async fn manage(user: &User, invitation: &StaffInvitation) -> laravel::Result<Access> {
        let member =
            ShopMember::first_where(ShopMember::shop_id.eq(invitation.shop_id) & ShopMember::user_id.eq(user.id))
                .await?;
        match member {
            Some(m) if m.is_owner() => Ok(Access::allow()),
            Some(_) => Ok(Access::deny("Hanya owner yang bisa mengelola staf.")),
            None => Ok(Access::deny_as_not_found()),
        }
    }
}

#[factory(StaffInvitation)]
pub struct StaffInvitationFactory;

impl StaffInvitationFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<StaffInvitation> {
        create!(StaffInvitation {
            shop: Shop::factory(),
            email: format!("staf{}@contoh.com", fake.unique().number::<u32>(1_000..=999_999)),
            token: laravel::str::random(32),
            expires_at: laravel::now() + (24 * STAFF_INVITE_TTL_DAYS).hours(),
            created_at: laravel::now(),
        })
    }
}
