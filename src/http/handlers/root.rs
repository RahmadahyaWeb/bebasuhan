use laravel::auth::Auth;
use laravel::prelude::*;

use crate::http::handlers::{admin, dashboard, landing, shop};
use crate::http::middleware::site::current_site;
use crate::models::User;
use crate::support::host::Site;

#[laravel::auth::page(home)]
pub async fn show(auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    match current_site() {
        Site::Landing => Ok(landing::show().await.into_response()),
        Site::App => dashboard::show(auth, request).await,
        Site::Admin => admin::shops::index(auth).await,
        Site::Shop { slug } => Ok(shop::show(slug).await?.into_response()),
        Site::None => Err(laravel::abort(404)),
    }
}
