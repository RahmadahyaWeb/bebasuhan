use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::admin;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct SlotForm {
    #[validate(required)]
    pub slot: String,
}

/// Manual switch between the main and backup Bebasuhan numbers.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<SlotForm>,
) -> laravel::Result<Redirect> {
    let back = Redirect::to("/wa");
    Ok(match admin::switch_wa_slot(&user, &form.slot).await? {
        Ok(_) => back.with("status", "Nomor aktif dipindah."),
        Err(msg) => back.with("error", msg),
    })
}
