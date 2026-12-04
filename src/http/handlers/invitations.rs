use laravel::auth::Auth;
use laravel::head::{self, Head, Robots};
use laravel::prelude::*;
use laravel::view::View;

use crate::actions::staff;
use crate::http::handlers::root;
use crate::models::User;

pub const PENDING_INVITE_KEY: &str = "pending_invite_token";

#[laravel::input]
#[validate(authenticated)]
pub struct AcceptForm {}

pub async fn show(auth: Auth<User>, Params(token): Params<String>, session: Session) -> laravel::Result<View> {
    head::merge(Head::new().title("Undangan staf").robots(Robots::None));
    let invite = staff::find_invitation_by_token(&token).await?;
    let user = auth.user().await?;

    let Some(invite) = invite else {
        session.forget(PENDING_INVITE_KEY);
        return Ok(view("auth.invitation", data! { state => "not_found" }));
    };
    if invite.accepted_at.is_some() {
        session.forget(PENDING_INVITE_KEY);
        return Ok(view(
            "auth.invitation",
            data! { state => "accepted", shop_name => invite.shop.name.clone() },
        ));
    }
    if invite.is_expired() {
        session.forget(PENDING_INVITE_KEY);
        return Ok(view(
            "auth.invitation",
            data! {
                state => "expired",
                shop_name => invite.shop.name.clone(),
                email => invite.email.clone(),
            },
        ));
    }

    let path = format!("/undangan/{token}");
    let email_matches = user
        .as_ref()
        .is_some_and(|u| u.email.to_lowercase() == invite.email.to_lowercase());
    if user.is_none() {
        // Login/register bring the guest back here; a fresh account passes through the dashboard first.
        session.put("url.intended", path.clone());
        session.put(PENDING_INVITE_KEY, token.clone());
    } else {
        session.forget(PENDING_INVITE_KEY);
    }

    Ok(view(
        "auth.invitation",
        data! {
            state => "open",
            token,
            shop_name => invite.shop.name.clone(),
            inviter_name => invite.inviter.as_ref().map(|u| u.name.clone()),
            branch_name => invite.branch.as_ref().map(|b| b.name.clone()),
            email => invite.email.clone(),
            signed_in => user.is_some(),
            current_email => user.as_ref().map(|u| u.email.clone()),
            email_matches,
        },
    ))
}

pub async fn accept(
    auth: Auth<User>,
    Params(token): Params<String>,
    session: Session,
    Valid(_form): Valid<AcceptForm>,
) -> laravel::Result<Redirect> {
    let Some(user) = auth.user().await? else {
        return Err(laravel::abort(401));
    };
    match staff::accept_invitation(&token, &user).await? {
        Ok(shop) => {
            session.forget(PENDING_INVITE_KEY);
            session.put("current_shop_id", shop.id);
            Ok(redirect!(root::show).with("status", format!("Kamu sekarang staf {}.", shop.name)))
        }
        Err(msg) => Ok(Redirect::to(format!("/undangan/{token}")).with("error", msg)),
    }
}
