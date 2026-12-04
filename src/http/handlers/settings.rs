use laravel::auth::Authenticated;
use laravel::head::{self, Head, Robots};
use laravel::prelude::*;
use laravel::view::View;

use crate::http::handlers::dashboard;
use crate::models::User;
use crate::support::tenant::ShopScope;

pub async fn index(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_owner(&user, session).await?;
    let (_, setup) = dashboard::share_chrome(&request, &user, &scope, "settings").await?;
    head::merge(Head::new().title("Pengaturan").robots(Robots::None));

    Ok(view(
        "dashboard.settings.index",
        data! { setup, is_pro => scope.shop.is_pro() },
    ))
}
