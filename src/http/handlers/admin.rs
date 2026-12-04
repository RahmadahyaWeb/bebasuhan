use laravel::auth::Auth;
use laravel::head::{self, Head, Robots};
use laravel::prelude::*;

use crate::http::handlers::auth as auth_handler;
use crate::models::{Shop, User};

pub async fn show(auth: Auth<User>) -> laravel::Result<Response> {
    let Some(user) = auth.user().await? else {
        return Ok(redirect!(auth_handler::show_login).into_response());
    };

    if !user.is_admin {
        return Err(laravel::abort(403));
    }

    head::merge(Head::new().title("Super-Admin").robots(Robots::None));

    let total_shops = Shop::query().count().await?;

    Ok(view("admin.index", data! { user, total_shops }).into_response())
}
