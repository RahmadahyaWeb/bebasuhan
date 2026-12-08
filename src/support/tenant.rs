use laravel::errors::Status;
use laravel::prelude::*;

use crate::models::{Branch, Shop, ShopMember, ShopRole, User};

#[derive(Debug, thiserror::Error, Status)]
pub enum TenantAccessError {
    #[error("Hanya pemilik toko yang bisa mengakses halaman ini.")]
    #[status(403)]
    OwnerRequired,
    #[error("Toko ini sedang ditangguhkan oleh Bebasuhan.")]
    #[status(403)]
    ShopSuspended,
    #[error("Akun staf terkunci pada paket Gratis.")]
    #[status(403)]
    StaffLocked,
}

/// Verified proof that `user_id` is an active member of `shop_id`.
/// Can only be constructed by `ShopScope::for_user` or `ShopScope::resolve`.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct ShopScope {
    pub shop_id: u64,
    pub user_id: u64,
    pub role: ShopRole,
    pub branch_id: Option<u64>,
    /// Branch filter for lists and counts: staff lock, or the owner's session pick (`None` = all branches).
    pub active_branch_id: Option<u64>,
    pub shop: Shop,
}

pub const ACTIVE_BRANCH_SESSION_KEY: &str = "active_branch_id";

impl ShopScope {
    /// Load and verify active membership for `user` in `shop_id`.
    /// Returns `404` if the user is not a member of the shop so foreign shop IDs cannot be probed.
    pub async fn for_user(user: &User, shop_id: u64) -> laravel::Result<Self> {
        let Some((shop, member)) = ShopMember::find_active_for_user(user.id, shop_id).await? else {
            return Err(laravel::abort(404));
        };

        if shop.is_suspended() {
            return Err(laravel::abort(403));
        }

        if member.role == ShopRole::Staf && !shop.is_pro() {
            return Err(laravel::abort(403));
        }

        Ok(Self {
            shop_id: shop.id,
            user_id: user.id,
            role: member.role,
            branch_id: member.branch_id,
            active_branch_id: member.branch_id,
            shop,
        })
    }

    /// Resolve the active shop for `user`, preferring `preferred_shop_id` if provided
    /// and falling back to their earliest membership.
    pub async fn resolve(user: &User, preferred_shop_id: Option<u64>) -> laravel::Result<Option<Self>> {
        if let Some(shop_id) = preferred_shop_id
            && let Some((shop, member)) = ShopMember::find_active_for_user(user.id, shop_id).await?
        {
            return Ok(Self::from_loaded(user, shop, member));
        }

        let Some(member) = ShopMember::query()
            .filter(ShopMember::user_id.eq(user.id))
            .order_by(ShopMember::id.asc())
            .first()
            .await?
        else {
            return Ok(None);
        };

        let Some(shop) = Shop::find(member.shop_id).await? else {
            return Ok(None);
        };

        Ok(Self::from_loaded(user, shop, member))
    }

    fn from_loaded(user: &User, shop: Shop, member: ShopMember) -> Option<Self> {
        if shop.is_suspended() {
            return None;
        }
        if member.role == ShopRole::Staf && !shop.is_pro() {
            return None;
        }

        Some(Self {
            shop_id: shop.id,
            user_id: user.id,
            role: member.role,
            branch_id: member.branch_id,
            active_branch_id: member.branch_id,
            shop,
        })
    }

    /// True when the user's only reason to have no scope is being staff of a Gratis shop (PRD 2.4).
    pub async fn is_locked_staff(user: &User) -> laravel::Result<bool> {
        let memberships = ShopMember::query()
            .filter(ShopMember::user_id.eq(user.id))
            .with(ShopMember::shop)
            .get()
            .await?;
        Ok(!memberships.is_empty()
            && memberships
                .iter()
                .all(|m| m.role == ShopRole::Staf && !m.shop.is_pro() && !m.shop.is_suspended()))
    }

    /// True when the user belongs to a suspended shop: they get 403, never the new-shop wizard.
    pub async fn is_suspended_member(user: &User) -> laravel::Result<bool> {
        let memberships = ShopMember::query()
            .filter(ShopMember::user_id.eq(user.id))
            .with(ShopMember::shop)
            .get()
            .await?;
        Ok(memberships.iter().any(|m| m.shop.is_suspended()))
    }

    /// Apply the session branch pick (validated against this shop's branches). Locked staff keep their branch.
    pub async fn with_active_branch(mut self, session: &Session) -> laravel::Result<Self> {
        if self.role == ShopRole::Staf && self.branch_id.is_some() {
            self.active_branch_id = self.branch_id;
            return Ok(self);
        }
        let picked: Option<u64> = session.get(ACTIVE_BRANCH_SESSION_KEY);
        self.active_branch_id = match picked {
            Some(id) if self.branches().await?.iter().any(|b| b.id == id) => Some(id),
            _ => None,
        };
        Ok(self)
    }

    pub fn is_owner(&self) -> bool {
        self.role == ShopRole::Owner
    }

    pub fn require_owner(&self) -> laravel::Result<()> {
        if !self.is_owner() {
            return Err(TenantAccessError::OwnerRequired.into());
        }

        Ok(())
    }

    /// Staff locked to a single branch cannot override their branch filter.
    pub fn effective_branch_id(&self, requested_branch_id: Option<u64>) -> Option<u64> {
        if self.role == ShopRole::Staf && self.branch_id.is_some() {
            return self.branch_id;
        }

        requested_branch_id
    }

    pub async fn branches(&self) -> laravel::Result<Vec<Branch>> {
        Branch::for_shop(self).order_by(Branch::id.asc()).get().await
    }

    pub async fn find_branch_or_fail(&self, branch_id: u64) -> laravel::Result<Branch> {
        Branch::for_shop(self)
            .filter(Branch::id.eq(branch_id))
            .first_or_fail()
            .await
    }

    pub async fn resolve_active(user: &User, session: &Session) -> laravel::Result<Self> {
        let preferred_shop_id: Option<u64> = session.get("current_shop_id");
        let Some(scope) = Self::resolve(user, preferred_shop_id).await? else {
            if Self::is_suspended_member(user).await? {
                return Err(TenantAccessError::ShopSuspended.into());
            }
            if Self::is_locked_staff(user).await? {
                return Err(TenantAccessError::StaffLocked.into());
            }
            return Err(laravel::abort(403));
        };
        scope.with_active_branch(session).await
    }

    pub async fn resolve_owner(user: &User, session: &Session) -> laravel::Result<Self> {
        let scope = Self::resolve_active(user, session).await?;
        scope.require_owner()?;
        Ok(scope)
    }
}
