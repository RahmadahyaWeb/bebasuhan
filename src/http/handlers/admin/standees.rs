use laravel::auth::Authenticated;
use laravel::head::{self, Head, Robots};
use laravel::prelude::*;
use laravel::validation::invalid;
use laravel::view::View;
use serde::Serialize;

use crate::actions::admin::ADMIN_TZ;
use crate::actions::standee;
use crate::models::{STANDEE_STATUSES, StandeeStatus, User};
use crate::support::format::{format_datetime_tz, phone_display};

#[derive(Serialize)]
struct StatusOption {
    value: &'static str,
    label: &'static str,
}

#[derive(Serialize)]
struct StandeeRowView {
    id: u64,
    status: &'static str,
    status_label: &'static str,
    quantity: i32,
    free_quantity: i32,
    shop_id: u64,
    shop_name: String,
    branch_name: String,
    created_label: String,
    recipient_name: String,
    phone: String,
    phone_label: String,
    address: String,
    admin_note: Option<String>,
}

pub async fn index() -> laravel::Result<View> {
    head::merge(Head::new().title("Standee · Super-admin").robots(Robots::None));
    let requests: Vec<StandeeRowView> = standee::admin_queue()
        .await?
        .into_iter()
        .map(|r| StandeeRowView {
            id: r.id,
            status: r.status.key(),
            status_label: r.status.admin_label(),
            quantity: r.quantity,
            free_quantity: r.free_quantity,
            shop_id: r.shop_id,
            shop_name: r.shop.name.clone(),
            branch_name: r.branch.name.clone(),
            created_label: format_datetime_tz(r.created_at, ADMIN_TZ),
            recipient_name: r.recipient_name.clone(),
            phone_label: phone_display(&r.phone),
            phone: r.phone.clone(),
            address: r.address.clone(),
            admin_note: r.admin_note.clone(),
        })
        .collect();
    let statuses: Vec<StatusOption> = STANDEE_STATUSES
        .iter()
        .map(|s: &StandeeStatus| StatusOption {
            value: s.key(),
            label: s.admin_label(),
        })
        .collect();
    Ok(view(
        "admin.standees",
        data! { requests, statuses, admin_nav => "standees" },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct StandeeStatusForm {
    #[validate(required.message("Pilih status."))]
    pub status: String,
    pub note: Option<String>,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<StandeeStatusForm>,
) -> laravel::Result<Redirect> {
    let note = form.note.as_deref().unwrap_or_default();
    match standee::update_status(&user, id, &form.status, note).await? {
        None => Err(laravel::abort(404)),
        Some(Err(msg)) => invalid!(status => msg),
        Some(Ok(())) => Ok(Redirect::to("/standee").with("status", "Status diperbarui.")),
    }
}
