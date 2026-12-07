use laravel::auth::Passwords;
use laravel::hash::Password;
use laravel::head::{self, Head, Robots};
use laravel::model::update;
use laravel::prelude::*;
use laravel::view::View;

use crate::http::handlers::auth;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct ForgotPasswordForm {
    #[transform(lowercase)]
    #[validate(
        required.message("Isi alamat email."),
        email.message("Isi alamat email yang valid.")
    )]
    pub email: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct ResetPasswordForm {
    #[validate(required)]
    pub token: String,
    #[transform(lowercase)]
    #[validate(
        required.message("Isi alamat email."),
        email.message("Isi alamat email yang valid.")
    )]
    pub email: String,
    #[validate(
        required.message("Isi password baru."),
        password(min = 8).message("Password minimal 8 karakter."),
        confirmed.message("Konfirmasi password tidak cocok.")
    )]
    pub password: Password,
}

#[laravel::query]
pub struct ResetLinkQuery {
    #[default]
    pub email: String,
}

pub async fn show_forgot() -> View {
    head::merge(Head::new().title("Lupa Password").robots(Robots::None));

    view("auth.forgot-password", ())
}

pub async fn send_reset_link(
    passwords: Passwords<User>,
    Valid(form): Valid<ForgotPasswordForm>,
) -> laravel::Result<Redirect> {
    passwords.send_reset_link(&form.email).await?;

    Ok(Redirect::back().with(
        "status",
        "Jika email itu terdaftar, kami sudah mengirim link untuk atur ulang password.",
    ))
}

#[laravel::auth::page(reset_password)]
pub async fn show_reset(
    passwords: Passwords<User>,
    Params(token): Params<String>,
    Query(ResetLinkQuery { email }): Query<ResetLinkQuery>,
) -> laravel::Result<View> {
    head::merge(Head::new().title("Atur Ulang Password").robots(Robots::None));

    let valid = passwords.validate(&email, &token).await?.is_some();

    Ok(view(
        "auth.reset-password",
        data! {
            token,
            email,
            valid,
        },
    ))
}

pub async fn reset(passwords: Passwords<User>, Valid(form): Valid<ResetPasswordForm>) -> laravel::Result<Redirect> {
    let mut user = passwords.reset(&form.email, &form.token, &form.password).await?;

    // The link reached this inbox, so the address is proven (users migrated from Next start unverified).
    if user.email_verified_at.is_none() {
        update!(user {
            email_verified_at: laravel::now(),
        })
        .await?;
    }

    Ok(redirect!(auth::show_login).with("status", "Password baru tersimpan. Silakan masuk."))
}
