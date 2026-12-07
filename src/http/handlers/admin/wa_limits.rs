use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::admin;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct LimitsForm {
    #[validate(required.message("Isi batas per jam."))]
    pub hourly: String,
    #[validate(required.message("Isi batas per hari."))]
    pub daily: String,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<LimitsForm>,
) -> laravel::Result<Redirect> {
    match admin::update_wa_limits(&user, &form.hourly, &form.daily).await? {
        Ok(()) => Ok(Redirect::to("/wa").with("status", "Batas kirim disimpan.")),
        Err(msg) => invalid!(daily => msg),
    }
}
