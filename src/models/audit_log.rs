use laravel::auth::{Access, policy};
use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::{Shop, ShopMember, User};
use crate::support::tenant::ShopScope;

#[model]
pub struct AuditLog {
    pub id: u64,
    /// None for platform-wide admin actions.
    pub shop_id: Option<u64>,
    pub actor_user_id: Option<u64>,
    pub action: String,
    pub target_type: String,
    pub target_id: String,
    pub meta: Option<serde_json::Value>,
    pub created_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Option<Shop>>,
    #[belongs_to(foreign_key = "actor_user_id")]
    pub actor: BelongsTo<Option<User>>,
}

impl AuditLog {
    pub fn for_shop(scope: &ShopScope) -> laravel::db::Builder<Self> {
        Self::query().filter(Self::shop_id.eq(scope.shop_id))
    }
}

pub struct AuditLogPolicy;

#[policy]
impl AuditLogPolicy {
    pub async fn view(user: &User, log: &AuditLog) -> laravel::Result<Access> {
        let Some(shop_id) = log.shop_id else {
            return Ok(Access::deny_as_not_found());
        };
        let Some((shop, member)) = ShopMember::find_active_for_user(user.id, shop_id).await? else {
            return Ok(Access::deny_as_not_found());
        };
        if shop.is_suspended() {
            return Ok(Access::deny("Toko ini sedang ditangguhkan oleh Bebasuhan."));
        }
        if !member.is_owner() {
            return Ok(Access::deny("Hanya owner yang bisa melihat riwayat perubahan."));
        }
        Ok(Access::allow())
    }
}
