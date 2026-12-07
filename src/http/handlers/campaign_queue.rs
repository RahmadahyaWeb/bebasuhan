use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::campaigns;
use crate::models::{QueueStatus, User};
use crate::support::tenant::ShopScope;
use crate::support::wa_templates::wa_me_link;

#[laravel::input]
#[validate(authenticated)]
pub struct QueueForm {
    #[validate(required, one_of("kirim", "lewati", "stop-promo"))]
    pub action: String,
}

/// One queue entry, owner or staff (PRD E3). "kirim" records the tap and opens wa.me in the form's new tab;
/// the message is sent by a person from the shop's own WA, never by Bebasuhan.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
    Valid(form): Valid<QueueForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_active(&user, &session).await?;
    if !scope.shop.is_pro() {
        return Err(laravel::abort(404));
    }
    let entry = campaigns::find_waiting(&scope, id).await?;
    let back = format!("/kampanye/{}", entry.campaign_id);
    if entry.customer.promo_opt_out || entry.customer.anonymized_at.is_some() {
        return Ok(Redirect::to(back).with("error", "Pelanggan ini sudah berhenti menerima promo."));
    }
    match form.action.as_str() {
        "kirim" => {
            campaigns::set_queue_status(&scope, id, QueueStatus::Terkirim).await?;
            Ok(Redirect::to(wa_me_link(&entry.customer.phone, Some(&entry.message))))
        }
        "lewati" => {
            campaigns::set_queue_status(&scope, id, QueueStatus::Dilewati).await?;
            Ok(Redirect::to(back).with("status", "Pesan dilewati."))
        }
        _ => {
            campaigns::opt_out_from_queue(&scope, id).await?;
            Ok(Redirect::to(back).with("status", "Pelanggan tidak akan dikirimi promo lagi."))
        }
    }
}
