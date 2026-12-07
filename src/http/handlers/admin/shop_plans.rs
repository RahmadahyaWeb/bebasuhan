use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::admin;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct PlanForm {
    #[validate(required.message("Pilih perubahan paket."))]
    pub change: String,
    pub reason: Option<String>,
}

/// Grant, extend or revoke Pro without an invoice; a reason is required (PRD F1).
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<PlanForm>,
) -> laravel::Result<Redirect> {
    let reason = form.reason.as_deref().unwrap_or_default();
    match admin::change_pro(&user, id, &form.change, reason).await? {
        None => Err(laravel::abort(404)),
        Some(Err(msg)) if msg.starts_with("Pilihan") => invalid!(change => msg),
        Some(Err(msg)) => invalid!(reason => msg),
        Some(Ok(())) => Ok(Redirect::to(format!("/toko/{id}")).with("status", "Paket diperbarui.")),
    }
}
