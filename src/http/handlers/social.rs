use laravel::auth::Auth;
use laravel::auth::social::{self, Provider};
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::http::handlers::{auth as auth_handler, root};
use crate::models::User;

pub async fn redirect(Params(provider): Params<Provider>) -> laravel::Result<Redirect> {
    if provider != Provider::GOOGLE {
        return Err(laravel::abort(404));
    }

    social::provider(provider)
        .with([("prompt", "select_account")])
        .redirect()
}

pub async fn callback(Params(provider): Params<Provider>, auth: Auth<User>) -> laravel::Result<Redirect> {
    if provider != Provider::GOOGLE {
        return Err(laravel::abort(404));
    }

    let profile = match social::user(provider).await {
        Ok(profile) => profile,
        Err(social::Error::Denied) => {
            return Ok(redirect!(auth_handler::show_login).with("status", "Login dengan Google dibatalkan."));
        }
        Err(error) => return Err(error.into()),
    };

    let Some(user) = find_or_create_user(&profile).await? else {
        return Ok(
            redirect!(auth_handler::show_login).with("error", "Akun Google ini belum memiliki email terverifikasi.")
        );
    };

    auth.login(&user).remember(true).await?;

    Ok(Redirect::intended(root::show, ()))
}

async fn find_or_create_user(profile: &social::User) -> laravel::Result<Option<User>> {
    if let Some(linked) =
        User::first_where(User::provider.eq(&profile.provider) & User::provider_id.eq(&profile.id)).await?
    {
        return Ok(Some(linked));
    }

    let Some(raw_email) = profile.verified_email() else {
        return Ok(None);
    };
    let email = raw_email.to_ascii_lowercase();

    if let Some(mut user) = User::first_where(User::email.eq(&email)).await? {
        // Clear any unverified password before linking so a pre-registered squatter cannot keep access.
        if user.email_verified_at.is_none() {
            update!(user {
                password: None,
                email_verified_at: laravel::now(),
            })
            .await?;
        }

        if user.provider.is_none() {
            update!(user {
                provider: &profile.provider,
                provider_id: &profile.id,
            })
            .await?;
        }

        return Ok(Some(user));
    }

    let name = profile
        .name
        .as_deref()
        .filter(|n| !n.trim().is_empty())
        .unwrap_or(&email);

    let user = create!(User {
        name,
        email: &email,
        email_verified_at: laravel::now(),
        provider: &profile.provider,
        provider_id: &profile.id,
    })
    .await?;

    Ok(Some(user))
}
