use laravel::auth::{Auth, MustVerifyEmail};
use laravel::head::{self, Head, Robots};
use laravel::prelude::*;
use laravel::view;

use crate::actions::dashboard::{DashQueueCounts, DashSetupStatus, load_chrome_data, load_home_summary};
use crate::config::janjiyan::JanjiyanConfig;
use crate::http::handlers::{auth as auth_handler, verification, wizard};
use crate::models::User;
use crate::support::host::shop_origin;
use crate::support::tenant::ShopScope;

pub async fn share_chrome(
    request: &Request,
    user: &User,
    scope: &ShopScope,
    nav: &str,
) -> laravel::Result<(DashQueueCounts, DashSetupStatus)> {
    let config = laravel::config();
    let root_domain = &config.section::<JanjiyanConfig>().root_domain;
    let public_url = shop_origin(&request.origin(), root_domain, &scope.shop.slug);
    let (counts, setup) = load_chrome_data(scope).await?;

    view::share("dash_user", user.clone());
    view::share("dash_shop", scope.shop.clone());
    view::share("dash_is_owner", scope.is_owner());
    view::share("dash_public_url", public_url);
    view::share("dash_nav", nav.to_owned());
    view::share("dash_counts", counts.clone());
    view::share("dash_setup", setup.clone());

    Ok((counts, setup))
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

    head::merge(Head::new().title("Beranda").robots(Robots::None));

    let (counts, setup) = share_chrome(&request, &user, &scope, "home").await?;

    let config = laravel::config();
    let root_domain = &config.section::<JanjiyanConfig>().root_domain;
    let public_url = shop_origin(&request.origin(), root_domain, &scope.shop.slug);
    let summary = load_home_summary(&scope, &user.name, &counts, &setup).await?;

    Ok(view(
        "dashboard.index",
        data! {
            user => Some(user),
            shop => Some(scope.shop),
            summary,
            public_url => Some(public_url),
        },
    )
    .into_response())
}
