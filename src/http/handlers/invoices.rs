use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::billing;
use crate::models::User;
use crate::support::tenant::ShopScope;

#[laravel::input]
#[validate(authenticated)]
pub struct InvoiceForm {
    #[validate(required.message("Pilih bulanan atau tahunan."))]
    pub period: String,
    #[validate(required.message("Isi jumlah cabang."))]
    pub branch_count: String,
}

/// New Pro invoice. Only period and branch count come from the form; price and total are set on the server.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<InvoiceForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    match billing::create_invoice(&scope, &form.period, &form.branch_count).await? {
        Ok(_) => Ok(Redirect::to("/langganan")),
        Err(msg) => invalid!(branch_count => msg),
    }
}
