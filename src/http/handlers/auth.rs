use laravel::auth::{Auth, EmailVerification};
use laravel::hash::Password;
use laravel::head::{self, Head, Robots};
use laravel::model::create;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::ValidRequest;
use laravel::view::View;

use crate::http::handlers::{root, verification};
use crate::http::middleware::site::current_site;
use crate::models::User;
use crate::support::host::SiteKind;

#[laravel::input]
#[validate(anyone)]
pub struct LoginForm {
    #[transform(lowercase)]
    #[validate(
        required.message("Isi alamat email."),
        email.message("Isi alamat email yang valid.")
    )]
    pub email: String,
    #[validate(required.message("Isi password."))]
    pub password: Password,
    #[serde(default)]
    pub remember: bool,
}

#[laravel::input]
#[validate(anyone)]
pub struct RegisterForm {
    #[validate(
        required.message("Isi nama kamu."),
        max_length(255).message("Nama maksimal 255 karakter.")
    )]
    pub name: String,
    #[transform(lowercase)]
    #[validate(
        bail,
        required.message("Isi alamat email."),
        email.message("Isi alamat email yang valid."),
        unique(User::email).message("Email ini sudah terdaftar. Silakan masuk.")
    )]
    pub email: String,
    #[validate(
        required.message("Isi password."),
        password(min = 8).message("Password minimal 8 karakter."),
        confirmed.message("Konfirmasi password tidak cocok.")
    )]
    pub password: Password,
}

#[laravel::auth::page(login)]
pub async fn show_login() -> View {
    head::merge(Head::new().title("Masuk").robots(Robots::None));

    let is_admin = current_site().kind() == Some(SiteKind::Admin);

    view("auth.login", data! { is_admin })
}

pub async fn login(auth: Auth<User>, input: ValidRequest<LoginForm>) -> laravel::Result<Redirect> {
    let limit = Limit::per_minute(5);
    let key = format!("login:{}|{}", input.email.to_lowercase(), input.request().ip());

    rate_limit::check(&key, limit).await??;

    if let Err(error) = auth
        .attempt(&input.email, &input.password)
        .remember(input.remember)
        .await
    {
        rate_limit::hit(&key, limit).await?;
        return Err(error);
    }

    rate_limit::clear(&key).await?;

    Ok(Redirect::intended(root::show, ()))
}

pub async fn show_register() -> View {
    head::merge(Head::new().title("Daftar").robots(Robots::None));

    view("auth.register", ())
}

pub async fn register(
    auth: Auth<User>,
    verification: EmailVerification<User>,
    Valid(form): Valid<RegisterForm>,
) -> laravel::Result<Redirect> {
    let user = create!(User {
        name: &form.name,
        email: &form.email,
        password: &form.password,
    })
    .await?;

    auth.login(&user).remember(true).await?;
    verification.send_link(&user).await?;

    Ok(redirect!(verification::notice))
}

pub async fn logout(auth: Auth<User>) -> laravel::Result<Redirect> {
    auth.logout().await?;

    Ok(redirect!(show_login).with("status", "Kamu sudah keluar."))
}
