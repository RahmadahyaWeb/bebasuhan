use laravel::auth::{Access, policy};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Branch, Shop, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ShopRole {
    Owner,
    Staf,
}

#[model]
pub struct ShopMember {
    pub id: u64,
    pub shop_id: u64,
    pub user_id: u64,
    pub role: ShopRole,
    pub branch_id: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Shop>,
    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub branch: BelongsTo<Option<Branch>>,
}

impl ShopMember {
    pub fn is_owner(&self) -> bool {
        self.role == ShopRole::Owner
    }

    pub fn for_shop(scope: &crate::support::tenant::ShopScope) -> laravel::db::Builder<Self> {
        Self::query().filter(Self::shop_id.eq(scope.shop_id))
    }

    pub async fn find_active_for_user(user_id: u64, shop_id: u64) -> laravel::Result<Option<(Shop, ShopMember)>> {
        let Some(member) = Self::first_where(Self::shop_id.eq(shop_id) & Self::user_id.eq(user_id)).await? else {
            return Ok(None);
        };

        let Some(shop) = Shop::find(shop_id).await? else {
            return Ok(None);
        };

        Ok(Some((shop, member)))
    }
}

pub struct ShopMemberPolicy;

#[policy]
impl ShopMemberPolicy {
    pub async fn view(user: &User, target: &ShopMember) -> laravel::Result<Access> {
        let is_member = ShopMember::query()
            .filter(ShopMember::shop_id.eq(target.shop_id) & ShopMember::user_id.eq(user.id))
            .exists()
            .await?;

        if is_member {
            Ok(Access::allow())
        } else {
            Ok(Access::deny_as_not_found())
        }
    }

    pub async fn manage(user: &User, target: &ShopMember) -> laravel::Result<Access> {
        let member =
            ShopMember::first_where(ShopMember::shop_id.eq(target.shop_id) & ShopMember::user_id.eq(user.id)).await?;

        match member {
            Some(m) if m.is_owner() => Ok(Access::allow()),
            Some(_) => Ok(Access::deny("Hanya owner yang bisa mengelola staf.")),
            None => Ok(Access::deny_as_not_found()),
        }
    }
}

#[factory(ShopMember)]
pub struct ShopMemberFactory;

impl ShopMemberFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<ShopMember> {
        create!(ShopMember {
            shop: Shop::factory(),
            user: User::factory(),
            role: ShopRole::Owner,
        })
    }

    pub fn staff(self) -> Self {
        self.state(|member, _| member.role(ShopRole::Staf))
    }
}
