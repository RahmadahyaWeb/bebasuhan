use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::admin;
use crate::http::handlers::admin::ReasonRequest;
use crate::models::User;

/// Reject a proof with a reason the owner sees on the billing page.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    input: ReasonRequest,
) -> laravel::Result<Redirect> {
    let (form, _) = input.into_parts();
    match admin::reject_invoice(&user, id, form.reason()).await? {
        Ok(()) => Ok(Redirect::to("/tagihan").with("status", "Tagihan ditolak.")),
        Err(msg) if msg.starts_with("Tulis alasan") => invalid!(reason => msg),
        Err(msg) => Ok(Redirect::to("/tagihan").with("error", msg)),
    }
}
