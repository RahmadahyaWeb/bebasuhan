use laravel::auth::{Auth, MustVerifyEmail};
use laravel::head::{self, Head, Robots};
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use laravel::view;

use crate::actions::dashboard::{DashQueueCounts, DashSetupStatus, load_chrome_data, load_home_summary};
use crate::actions::quota::{self, FREE_ORDER_LIMIT};
use crate::config::janjiyan::JanjiyanConfig;
use crate::http::handlers::{auth as auth_handler, verification, wizard};
use crate::models::User;
use crate::support::format::format_datetime_tz;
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
    let branches = scope.branches().await?;
    let active_branch_name = scope
        .active_branch_id
        .and_then(|id| branches.iter().find(|b| b.id == id))
        .map(|b| b.name.clone());
    view::share("dash_is_pro", scope.shop.is_pro());
    view::share("dash_branches", branches);
    view::share("dash_active_branch_id", scope.active_branch_id);
    view::share("dash_active_branch_name", active_branch_name);
    view::share("dash_branch_locked", !scope.is_owner() && scope.branch_id.is_some());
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

    if let Some(token) = session.get::<String>(crate::http::handlers::invitations::PENDING_INVITE_KEY) {
        return Ok(Redirect::to(format!("/undangan/{token}")).into_response());
    }

    let Some(scope) = ShopScope::resolve(&user, preferred_shop_id).await? else {
        if ShopScope::is_suspended_member(&user).await? {
            return Ok(Redirect::to("/ditangguhkan").into_response());
        }
        if ShopScope::is_locked_staff(&user).await? {
            return Ok(redirect!(crate::http::handlers::staff::locked).into_response());
        }
        return Ok(redirect!(wizard::step1).into_response());
    };
    let scope = scope.with_active_branch(session).await?;

    head::merge(Head::new().title("Beranda").robots(Robots::None));

    let (counts, setup) = share_chrome(&request, &user, &scope, "home").await?;

    let config = laravel::config();
    let root_domain = &config.section::<JanjiyanConfig>().root_domain;
    let public_url = shop_origin(&request.origin(), root_domain, &scope.shop.slug);
    let summary = load_home_summary(&scope, &user.name, &counts, &setup).await?;
    let now: Timestamp = laravel::now().into();
    let pro_ends_label = match scope.shop.pro_until {
        Some(until) if scope.is_owner() && scope.shop.is_pro() && until > now && until <= now + (24 * 7).hours() => {
            Some(format_datetime_tz(until, &scope.shop.timezone))
        }
        _ => None,
    };
    let quota = if scope.is_owner() {
        quota::scope_quota(&scope).await?
    } else {
        None
    };

    Ok(view(
        "dashboard.index",
        data! {
            user => Some(user),
            shop => Some(scope.shop),
            summary,
            quota,
            pro_ends_label,
            free_order_limit => FREE_ORDER_LIMIT,
            public_url => Some(public_url),
        },
    )
    .into_response())
}

pub async fn suspended(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Response> {
    let preferred_shop_id: Option<u64> = request.session()?.get("current_shop_id");
    if ShopScope::resolve(&user, preferred_shop_id).await?.is_some() || !ShopScope::is_suspended_member(&user).await? {
        return Ok(Redirect::to("/").into_response());
    }

    head::merge(Head::new().title("Toko ditangguhkan").robots(Robots::None));

    Ok(view("auth.suspended", ()).into_response())
}
