use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::loyalty;
use crate::models::User;
use crate::support::tenant::ShopScope;

/// Resets a customer's stamp card to 0 (owner or staff, Pro). Reward vouchers already made stay active.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_active(&user, &session).await?;
    match loyalty::reset_customer_card(&scope, id).await? {
        Ok(_) => Ok(Redirect::to(format!("/pelanggan/{id}")).with("status", "Kartu stempel direset ke 0.")),
        Err("Pelanggan tidak ditemukan.") => Err(laravel::abort(404)),
        Err(msg) => Ok(Redirect::to(format!("/pelanggan/{id}")).with("status", msg)),
    }
}
