use laravel::auth::{Auth, MustVerifyEmail};
use laravel::head::{self, Head, Robots};
use laravel::prelude::*;
use laravel::view;

use crate::config::janjiyan::JanjiyanConfig;
use crate::http::handlers::{auth as auth_handler, verification, wizard};
use crate::models::{Branch, User};
use crate::support::host::shop_origin;
use crate::support::tenant::ShopScope;

pub fn share_chrome(request: &Request, user: &User, scope: &ShopScope, nav: &str) {
    let config = laravel::config();
    let root_domain = &config.section::<JanjiyanConfig>().root_domain;
    let public_url = shop_origin(&request.origin(), root_domain, &scope.shop.slug);

    view::share("dash_user", user.clone());
    view::share("dash_shop", scope.shop.clone());
    view::share("dash_is_owner", scope.is_owner());
    view::share("dash_public_url", public_url);
    view::share("dash_nav", nav.to_owned());
}

pub async fn show(auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    let Some(user) = auth.user().await? else {
        return Ok(redirect!(auth_handler::show_login).into_response());
    };

    if !user.has_verified_email() {
        return Ok(redirect!(verification::notice).into_response());
    }

    let session = request.session()?;
    let preferred_shop_id: Option<u64> = session.get("current_shop_id");

    let Some(scope) = ShopScope::resolve(&user, preferred_shop_id).await? else {
        return Ok(redirect!(wizard::step1).into_response());
    };

    head::merge(Head::new().title("Dashboard").robots(Robots::None));

    share_chrome(&request, &user, &scope, "home");

    let config = laravel::config();
    let root_domain = &config.section::<JanjiyanConfig>().root_domain;
    let public_url = shop_origin(&request.origin(), root_domain, &scope.shop.slug);
    let branches = Branch::for_shop(&scope).order_by(Branch::id.asc()).get().await?;

    Ok(view(
        "dashboard.index",
        data! {
            user => Some(user),
            shop => Some(scope.shop),
            branches,
            public_url => Some(public_url),
        },
    )
    .into_response())
}
