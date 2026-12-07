use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::admin;
use crate::models::User;

/// Approve a proof: Pro is extended and the owner hears by WA.
pub async fn store(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    let back = Redirect::to("/tagihan");
    Ok(match admin::activate_invoice(&user, id).await? {
        Ok(grant) if grant.owner_notified => back.with("status", "Pro aktif. Kabar WA ke owner masuk antrean."),
        Ok(_) => back.with(
            "status",
            "Pro aktif. Owner belum mendaftarkan nomor WA, jadi kabari manual.",
        ),
        Err(msg) => back.with("error", msg),
    })
}
