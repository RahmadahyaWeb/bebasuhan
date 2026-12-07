use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::admin;
use crate::http::handlers::admin::ReasonRequest;
use crate::models::User;

/// Suspend a shop, with a reason kept in the audit log.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    input: ReasonRequest,
) -> laravel::Result<Redirect> {
    let (form, _) = input.into_parts();
    match admin::suspend_shop(&user, id, form.reason()).await? {
        None => Err(laravel::abort(404)),
        Some(Err(msg)) => invalid!(reason => msg),
        Some(Ok(())) => Ok(Redirect::to(format!("/toko/{id}")).with("status", "Toko ditangguhkan.")),
    }
}

pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    if !admin::unsuspend_shop(&user, id).await? {
        return Err(laravel::abort(404));
    }
    Ok(Redirect::to(format!("/toko/{id}")).with("status", "Toko aktif lagi."))
}
