use laravel::auth::Authenticated;
use laravel::head::{self, Head, Robots};
use laravel::mail;
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use laravel::view::View;
use serde::Serialize;

use crate::actions::staff;
use crate::config::janjiyan::JanjiyanConfig;
use crate::http::handlers::dashboard;
use crate::mail::StaffInvitationMail;
use crate::models::{ShopMember, ShopRole, StaffInvitation, User};
use crate::support::format::format_datetime_tz;
use crate::support::host::app_origin;
use crate::support::tenant::ShopScope;

#[laravel::input]
#[validate(authenticated)]
pub struct InviteForm {
    #[validate(required.message("Masukkan alamat email yang valid."))]
    pub email: String,
    pub branch_id: Option<u64>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct MemberAccessForm {
    pub branch_id: Option<u64>,
}

#[derive(Serialize)]
struct MemberView {
    id: u64,
    name: String,
    email: String,
    is_owner: bool,
    is_self: bool,
    branch_id: Option<u64>,
    branch_name: Option<String>,
}

#[derive(Serialize)]
struct InvitationView {
    id: u64,
    email: String,
    invite_url: String,
    branch_name: Option<String>,
    expires_label: String,
    expired: bool,
}

fn invite_url(request: &Request, token: &str) -> String {
    let config = laravel::config();
    let root_domain = &config.section::<JanjiyanConfig>().root_domain;
    format!("{}/undangan/{token}", app_origin(&request.origin(), root_domain))
}

pub async fn index(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_owner(&user, session).await?;
    dashboard::share_chrome(&request, &user, &scope, "staff").await?;
    head::merge(Head::new().title("Staf").robots(Robots::None));

    if !scope.shop.is_pro() {
        return Ok(view("dashboard.staff.index", data! { is_pro => false }));
    }

    let branches = scope.branches().await?;
    let branch_name = |id: Option<u64>| {
        id.and_then(|id| branches.iter().find(|b| b.id == id))
            .map(|b| b.name.clone())
    };

    let members: Vec<MemberView> = ShopMember::for_shop(&scope)
        .with(ShopMember::user)
        .order_by(ShopMember::role.asc())
        .order_by(ShopMember::id.asc())
        .get()
        .await?
        .into_iter()
        .map(|m| MemberView {
            id: m.id,
            name: m.user.name.clone(),
            email: m.user.email.clone(),
            is_owner: m.role == ShopRole::Owner,
            is_self: m.user_id == user.id,
            branch_id: m.branch_id,
            branch_name: branch_name(m.branch_id),
        })
        .collect();
    let staff_count = members.iter().filter(|m| !m.is_owner).count();

    let invitations: Vec<InvitationView> = StaffInvitation::for_shop(&scope)
        .filter(StaffInvitation::accepted_at.is_null())
        .order_by(StaffInvitation::created_at.desc())
        .order_by(StaffInvitation::id.desc())
        .get()
        .await?
        .into_iter()
        .map(|inv| InvitationView {
            id: inv.id,
            invite_url: invite_url(&request, &inv.token),
            expired: inv.is_expired(),
            expires_label: format_datetime_tz(inv.expires_at, &scope.shop.timezone),
            branch_name: branch_name(inv.branch_id),
            email: inv.email,
        })
        .collect();

    let fresh_invite_url: Option<String> = session.get("staff_invite_url");

    Ok(view(
        "dashboard.staff.index",
        data! {
            is_pro => true,
            members,
            staff_count,
            invitations,
            branches,
            fresh_invite_url,
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    input: ValidRequest<InviteForm>,
) -> laravel::Result<Redirect> {
    let (form, request) = input.into_parts();
    let session = request.session()?;
    let scope = ShopScope::resolve_owner(&user, session).await?;

    let (invitation, branch) = match staff::create_invitation(&scope, &form.email, form.branch_id).await? {
        Ok(created) => created,
        Err(msg) => invalid!(email => msg),
    };

    let url = invite_url(&request, &invitation.token);
    let sent = mail::to(invitation.email.as_str())
        .send(StaffInvitationMail {
            shop_name: scope.shop.name.clone(),
            inviter_name: user.name.clone(),
            invite_url: url.clone(),
            branch_name: branch.map(|b| b.name),
        })
        .await;

    let notice = match sent {
        Ok(_) => format!("Undangan dikirim ke {}. Berlaku 7 hari.", invitation.email),
        Err(err) => {
            tracing::warn!(error = %err, "staff invite email failed");
            format!(
                "Undangan untuk {} tersimpan. Email tidak terkirim otomatis, jadi salin dan kirim link undangan di bawah.",
                invitation.email
            )
        }
    };

    Ok(redirect!(index).with("status", notice).with("staff_invite_url", url))
}

pub async fn destroy_invitation(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    if !staff::revoke_invitation(&scope, id).await? {
        return Err(laravel::abort(404));
    }
    Ok(redirect!(index).with("status", "Undangan dibatalkan."))
}

pub async fn update_member(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
    Valid(form): Valid<MemberAccessForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    match staff::update_member_branch(&scope, id, form.branch_id).await? {
        Ok(()) => Ok(redirect!(index).with("status", "Akses cabang staf diperbarui.")),
        Err(msg) if msg.starts_with("Anggota") => Err(laravel::abort(404)),
        Err(msg) => invalid!(branch_id => msg),
    }
}

pub async fn destroy_member(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    match staff::remove_member(&scope, id).await? {
        Ok(()) => Ok(redirect!(index).with("status", "Akses staf dihapus.")),
        Err(msg) if msg.starts_with("Anggota") => Err(laravel::abort(404)),
        Err(msg) => Ok(redirect!(index).with("error", msg)),
    }
}

/// Staff land here when their shop is on Gratis (staff accounts are Pro only, PRD 2.4).
pub async fn locked(Authenticated(_user): Authenticated<User>) -> View {
    head::merge(Head::new().title("Akun staf terkunci").robots(Robots::None));
    view("auth.staff-locked", ())
}
