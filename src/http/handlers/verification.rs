use laravel::auth::{EmailVerification, InvalidVerificationLink, MustVerifyEmail};
use laravel::head::{self, Head, Robots};
use laravel::prelude::*;
use laravel::url::InvalidSignature;

use crate::http::handlers::root;
use crate::models::User;

#[laravel::auth::page(verification_notice)]
pub async fn notice(user: Authenticated<User>) -> Response {
    if user.has_verified_email() {
        return Redirect::intended(root::show, ()).into_response();
    }

    head::merge(Head::new().title("Verifikasi Email").robots(Robots::None));

    view("auth.verify-email", data! { email => &user.email }).into_response()
}

pub async fn resend(user: Authenticated<User>, verification: EmailVerification<User>) -> laravel::Result<Redirect> {
    if user.has_verified_email() {
        return Ok(Redirect::intended(root::show, ()));
    }

    verification.send_link(&user).await?;

    Ok(Redirect::back().with("status", "Link verifikasi baru sudah kami kirim ke email kamu."))
}

#[laravel::auth::page(verify_email)]
pub async fn verify(verification: EmailVerification<User>) -> laravel::Result<Redirect> {
    if let Err(error) = verification.verify().await {
        if error.is::<InvalidSignature>() || error.is::<InvalidVerificationLink>() {
            return Ok(redirect!(notice).with(
                "error",
                "Link verifikasi sudah kedaluwarsa atau tidak valid. Minta link baru di bawah.",
            ));
        }

        return Err(error);
    }

    Ok(Redirect::intended(root::show, ()).with("status", "Email kamu berhasil diverifikasi."))
}
