use laravel::db;
use laravel::model::{create, update};
use laravel::time::ToSpan;

use crate::actions::audit;
use crate::models::{Branch, STAFF_INVITE_TTL_DAYS, Shop, ShopMember, ShopRole, StaffInvitation, User};
use crate::support::tenant::ShopScope;

pub fn normalize_invite_email(raw: &str) -> Option<String> {
    let email = raw.trim().to_lowercase();
    let (local, domain) = email.split_once('@')?;
    let valid = !email.is_empty()
        && email.len() <= 255
        && !local.is_empty()
        && !email.chars().any(char::is_whitespace)
        && !domain.contains('@')
        && domain
            .split_once('.')
            .is_some_and(|(a, b)| !a.is_empty() && !b.is_empty());
    valid.then_some(email)
}

async fn find_branch(scope: &ShopScope, branch_id: Option<u64>) -> laravel::Result<Result<Option<Branch>, String>> {
    let Some(id) = branch_id else {
        return Ok(Ok(None));
    };
    match Branch::for_shop(scope).filter(Branch::id.eq(id)).first().await? {
        Some(b) => Ok(Ok(Some(b))),
        None => Ok(Err("Cabang tidak ditemukan di toko ini.".to_owned())),
    }
}

pub async fn create_invitation(
    scope: &ShopScope,
    raw_email: &str,
    branch_id: Option<u64>,
) -> laravel::Result<Result<(StaffInvitation, Option<Branch>), String>> {
    scope.require_owner()?;
    if !scope.shop.is_pro() {
        return Ok(Err(
            "Akun staf hanya untuk paket Pro. Upgrade dulu untuk mengundang staf.".to_owned(),
        ));
    }
    let Some(email) = normalize_invite_email(raw_email) else {
        return Ok(Err("Masukkan alamat email yang valid.".to_owned()));
    };
    let branch = match find_branch(scope, branch_id).await? {
        Ok(b) => b,
        Err(msg) => return Ok(Err(msg)),
    };

    let member_user_ids: Vec<u64> = ShopMember::for_shop(scope).pluck(ShopMember::user_id).await?;
    if !member_user_ids.is_empty()
        && User::query()
            .filter(User::id.is_in(member_user_ids) & User::email.eq(&email))
            .exists()
            .await?
    {
        return Ok(Err("Email ini sudah terdaftar sebagai anggota toko.".to_owned()));
    }

    let invitation = db::transaction(async |_| {
        StaffInvitation::for_shop(scope)
            .filter(StaffInvitation::email.eq(&email) & StaffInvitation::accepted_at.is_null())
            .delete()
            .await?;

        let invitation = create!(StaffInvitation {
            shop: &scope.shop,
            branch_id: branch.as_ref().map(|b| b.id),
            email: &email,
            token: laravel::str::random(32),
            invited_by: Some(scope.user_id),
            expires_at: laravel::now() + (24 * STAFF_INVITE_TTL_DAYS).hours(),
            created_at: laravel::now(),
        })
        .await?;

        audit::record(
            scope,
            "staff.invite",
            "staff_invitation",
            invitation.id,
            Some(serde_json::json!({
                "email": email,
                "branchId": branch.as_ref().map(|b| b.id),
                "branchName": branch.as_ref().map(|b| b.name.clone()),
            })),
        )
        .await?;
        Ok(invitation)
    })
    .await?;

    Ok(Ok((invitation, branch)))
}

pub async fn revoke_invitation(scope: &ShopScope, invitation_id: u64) -> laravel::Result<bool> {
    scope.require_owner()?;
    let Some(invitation) = StaffInvitation::for_shop(scope)
        .filter(StaffInvitation::id.eq(invitation_id) & StaffInvitation::accepted_at.is_null())
        .first()
        .await?
    else {
        return Ok(false);
    };
    let email = invitation.email.clone();
    invitation.delete().await?;
    audit::record(
        scope,
        "staff.revoke_invite",
        "staff_invitation",
        invitation_id,
        Some(serde_json::json!({ "email": email })),
    )
    .await?;
    Ok(true)
}

pub async fn remove_member(scope: &ShopScope, member_id: u64) -> laravel::Result<Result<(), String>> {
    scope.require_owner()?;
    let Some(member) = ShopMember::for_shop(scope)
        .with(ShopMember::user)
        .filter(ShopMember::id.eq(member_id))
        .first()
        .await?
    else {
        return Ok(Err("Anggota tidak ditemukan.".to_owned()));
    };
    if member.role == ShopRole::Owner || member.user_id == scope.user_id {
        return Ok(Err("Akses owner tidak bisa dihapus dari halaman ini.".to_owned()));
    }
    let meta = serde_json::json!({
        "userId": member.user_id,
        "name": member.user.name,
        "email": member.user.email,
    });
    member.delete().await?;
    audit::record(scope, "staff.remove", "shop_member", member_id, Some(meta)).await?;
    Ok(Ok(()))
}

pub async fn update_member_branch(
    scope: &ShopScope,
    member_id: u64,
    branch_id: Option<u64>,
) -> laravel::Result<Result<(), String>> {
    scope.require_owner()?;
    let Some(mut member) = ShopMember::for_shop(scope)
        .with(ShopMember::user)
        .filter(ShopMember::id.eq(member_id) & ShopMember::role.eq(ShopRole::Staf))
        .first()
        .await?
    else {
        return Ok(Err("Anggota tidak ditemukan.".to_owned()));
    };
    let branch = match find_branch(scope, branch_id).await? {
        Ok(b) => b,
        Err(msg) => return Ok(Err(msg)),
    };
    let name = member.user.name.clone();
    update!(member {
        branch_id: branch.as_ref().map(|b| b.id)
    })
    .await?;
    audit::record(
        scope,
        "staff.update_access",
        "shop_member",
        member_id,
        Some(serde_json::json!({
            "name": name,
            "branchName": branch.as_ref().map(|b| b.name.clone()),
        })),
    )
    .await?;
    Ok(Ok(()))
}

pub async fn find_invitation_by_token(token: &str) -> laravel::Result<Option<StaffInvitation>> {
    if !(16..=64).contains(&token.len()) {
        return Ok(None);
    }
    StaffInvitation::query()
        .with(StaffInvitation::shop)
        .with(StaffInvitation::branch)
        .with(StaffInvitation::inviter)
        .filter(StaffInvitation::token.eq(token))
        .first()
        .await
}

/// Single-use acceptance: re-checks `accepted_at` under a row lock so two tabs can't both join.
pub async fn accept_invitation(token: &str, user: &User) -> laravel::Result<Result<Shop, String>> {
    let Some(invite) = find_invitation_by_token(token).await? else {
        return Ok(Err("Undangan tidak ditemukan atau sudah dibatalkan.".to_owned()));
    };
    if invite.accepted_at.is_some() {
        return Ok(Err("Undangan ini sudah digunakan.".to_owned()));
    }
    if invite.is_expired() {
        return Ok(Err(
            "Undangan ini sudah kedaluwarsa. Minta owner kirim ulang.".to_owned()
        ));
    }
    if !invite.shop.is_pro() {
        return Ok(Err(
            "Toko ini sedang memakai paket Gratis, jadi belum bisa menambah staf.".to_owned(),
        ));
    }
    if invite.email.to_lowercase() != user.email.trim().to_lowercase() {
        return Ok(Err(format!(
            "Undangan ini khusus untuk {}. Masuk dengan email tersebut untuk melanjutkan.",
            invite.email
        )));
    }

    let shop: Shop = Shop::clone(&invite.shop);
    let branch_name = invite.branch.as_ref().map(|b| b.name.clone());
    db::transaction(async |_| {
        let Some(mut fresh) = StaffInvitation::query()
            .filter(StaffInvitation::id.eq(invite.id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(Err("Undangan ini sudah digunakan.".to_owned()));
        };
        if fresh.accepted_at.is_some() {
            return Ok(Err("Undangan ini sudah digunakan.".to_owned()));
        }

        let exists = ShopMember::query()
            .filter(ShopMember::shop_id.eq(invite.shop_id) & ShopMember::user_id.eq(user.id))
            .exists()
            .await?;
        if !exists {
            create!(ShopMember {
                shop: &shop,
                user,
                role: ShopRole::Staf,
                branch_id: invite.branch_id,
            })
            .await?;
        }

        update!(fresh {
            accepted_at: laravel::now()
        })
        .await?;

        create!(crate::models::AuditLog {
            shop_id: Some(shop.id),
            actor_user_id: Some(user.id),
            action: "staff.accept_invite",
            target_type: "staff_invitation",
            target_id: invite.id.to_string(),
            meta: Some(serde_json::json!({
                "email": invite.email,
                "branchId": invite.branch_id,
                "branchName": branch_name,
            })),
            created_at: laravel::now(),
        })
        .await?;

        Ok(Ok(shop.clone()))
    })
    .await
}
