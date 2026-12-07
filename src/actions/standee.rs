use std::collections::HashMap;

use laravel::db;
use laravel::mail;
use laravel::model::{create, update};
use laravel::time::{Dates, Timestamp, ToSpan};
use serde_json::json;

use crate::actions::admin;
use crate::actions::wa::{self, EnqueueWaInput};
use crate::config::janjiyan::JanjiyanConfig;
use crate::mail::StandeeRequestAlertMail;
use crate::models::{Branch, MAX_STANDEE_QTY, ProPeriod, Shop, StandeeRequest, StandeeStatus, User, WaMessageKind};
use crate::support::shop_rules::normalize_whatsapp;
use crate::support::tenant::ShopScope;

pub struct StandeeInput<'a> {
    pub branch_id: &'a str,
    pub recipient_name: &'a str,
    pub phone: &'a str,
    pub address: &'a str,
    pub quantity: &'a str,
}

/// Field name and message of the first invalid input, checked like the Next form.
pub type StandeeError = (&'static str, String);

/// Free standees left per branch: yearly Pro gives 1 per branch per paid year (PRD E7).
pub async fn free_left_by_branch(shop: &Shop, now: Timestamp) -> laravel::Result<HashMap<u64, i32>> {
    let branch_ids: Vec<u64> = Branch::query()
        .filter(Branch::shop_id.eq(shop.id))
        .pluck(Branch::id)
        .await?;
    let yearly_until = shop
        .pro_until
        .filter(|until| shop.is_pro() && shop.pro_period == Some(ProPeriod::Tahunan) && *until > now);
    let Some(until) = yearly_until else {
        return Ok(branch_ids.into_iter().map(|id| (id, 0)).collect());
    };
    let year_start = until.in_tz("UTC").expect("UTC zone").minus(1.year()).timestamp();
    let used = StandeeRequest::query()
        .filter(
            StandeeRequest::shop_id.eq(shop.id)
                & StandeeRequest::status.ne(StandeeStatus::Batal)
                & StandeeRequest::created_at.ge(year_start),
        )
        .get()
        .await?;
    Ok(branch_ids
        .into_iter()
        .map(|id| {
            let taken: i32 = used.iter().filter(|r| r.branch_id == id).map(|r| r.free_quantity).sum();
            (id, if taken >= 1 { 0 } else { 1 })
        })
        .collect())
}

pub async fn requests_for_shop(scope: &ShopScope) -> laravel::Result<Vec<StandeeRequest>> {
    StandeeRequest::for_shop(scope)
        .with(StandeeRequest::branch)
        .order_by(StandeeRequest::created_at.desc())
        .order_by(StandeeRequest::id.desc())
        .get()
        .await
}

/// "Pesan standee": a request to the super-admin with the shipping address; the free part is decided here.
/// The admin hears by WA inside the transaction and by email after it (a failed email is only logged).
pub async fn create_request(
    scope: &ShopScope,
    input: StandeeInput<'_>,
    admin_url: &str,
) -> laravel::Result<Result<StandeeRequest, StandeeError>> {
    let recipient_name = input.recipient_name.trim();
    let address = input.address.trim();
    let name_len = recipient_name.chars().count();
    let address_len = address.chars().count();
    let quantity = input.quantity.trim().parse::<i32>().ok();
    let Some(quantity) = quantity.filter(|q| (1..=MAX_STANDEE_QTY).contains(q)) else {
        return Ok(Err(("quantity", format!("Jumlah standee 1 sampai {MAX_STANDEE_QTY}."))));
    };
    if !(2..=100).contains(&name_len) {
        return Ok(Err(("recipient_name", "Isi nama penerima.".to_owned())));
    }
    let Some(phone) = normalize_whatsapp(input.phone) else {
        return Ok(Err((
            "phone",
            "Isi nomor WA penerima, misal 0812 3456 7890.".to_owned(),
        )));
    };
    if !(10..=500).contains(&address_len) {
        return Ok(Err((
            "address",
            "Isi alamat kirim lengkap (minimal 10 karakter).".to_owned(),
        )));
    }
    let branch_id = input.branch_id.trim().parse::<u64>().unwrap_or(0);

    let res = db::transaction(async |_| {
        // Lock the shop so two quick requests cannot both take the free standee.
        let shop = Shop::query()
            .filter(Shop::id.eq(scope.shop_id))
            .lock_for_update()
            .first()
            .await?
            .ok_or_else(|| laravel::abort(404))?;
        let Some(branch) = Branch::query()
            .filter(Branch::shop_id.eq(scope.shop_id) & Branch::id.eq(branch_id))
            .first()
            .await?
        else {
            return Ok(Err(("branch_id", "Cabang tidak ditemukan.".to_owned())));
        };
        let now: Timestamp = laravel::now().into();
        let free_left = free_left_by_branch(&shop, now)
            .await?
            .get(&branch.id)
            .copied()
            .unwrap_or(0);
        let free_quantity = quantity.min(free_left);
        let request = create!(StandeeRequest {
            shop_id: shop.id,
            branch_id: branch.id,
            recipient_name: recipient_name.to_owned(),
            phone: phone.clone(),
            address: address.to_owned(),
            quantity,
            free_quantity,
            status: StandeeStatus::Baru,
            created_by: Some(scope.user_id),
        })
        .await?;

        let cfg = laravel::config();
        if let Some(admin_phone) = cfg
            .section::<JanjiyanConfig>()
            .super_admin_wa_phone
            .as_deref()
            .and_then(normalize_whatsapp)
        {
            let free = if free_quantity > 0 {
                format!(", {free_quantity} gratis (Pro tahunan)")
            } else {
                String::new()
            };
            wa::enqueue(EnqueueWaInput {
                shop_id: Some(shop.id),
                order_id: None,
                to_phone: admin_phone,
                kind: WaMessageKind::SystemAlert,
                body: format!(
                    "[Bebasuhan] Permintaan standee dari {} ({}): {quantity} buah{free}. Cek panel admin.",
                    shop.name, branch.name
                ),
            })
            .await?;
        }
        Ok(Ok((request, shop, branch)))
    })
    .await?;
    let (request, shop, branch) = match res {
        Ok(v) => v,
        Err(e) => return Ok(Err(e)),
    };

    let cfg = laravel::config();
    let admin_email = cfg
        .section::<JanjiyanConfig>()
        .super_admin_email
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    if let Some(email) = admin_email
        && let Err(err) = mail::to(email.as_str())
            .send(StandeeRequestAlertMail {
                shop_name: shop.name.clone(),
                shop_slug: shop.slug.clone(),
                branch_name: branch.name.clone(),
                quantity: request.quantity,
                free_quantity: request.free_quantity,
                recipient_name: request.recipient_name.clone(),
                phone: request.phone.clone(),
                address: request.address.clone(),
                admin_url: format!("{admin_url}/standee"),
            })
            .await
    {
        tracing::error!(%err, "Failed to email super-admin about a standee request");
    }
    Ok(Ok(request))
}

/// Super-admin queue: new first, then in progress, shipped, cancelled; oldest first inside each.
pub async fn admin_queue() -> laravel::Result<Vec<StandeeRequest>> {
    // MySQL sorts an ENUM by its declared order: baru, diproses, dikirim, batal.
    StandeeRequest::query()
        .with(StandeeRequest::shop)
        .with(StandeeRequest::branch)
        .order_by(StandeeRequest::status.asc())
        .order_by(StandeeRequest::created_at.asc())
        .order_by(StandeeRequest::id.asc())
        .limit(200)
        .get()
        .await
}

pub async fn new_request_count() -> laravel::Result<u64> {
    StandeeRequest::query()
        .filter(StandeeRequest::status.eq(StandeeStatus::Baru))
        .count()
        .await
}

pub async fn update_status(
    admin_user: &User,
    id: u64,
    raw_status: &str,
    raw_note: &str,
) -> laravel::Result<Option<Result<(), String>>> {
    let Some(status) = StandeeStatus::parse(raw_status) else {
        return Ok(Some(Err("Status tidak dikenal.".to_owned())));
    };
    let note: Option<String> = Some(raw_note.trim().chars().take(255).collect::<String>()).filter(|n| !n.is_empty());
    db::transaction(async |_| {
        let Some(mut row) = StandeeRequest::query()
            .filter(StandeeRequest::id.eq(id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(None);
        };
        let from = row.status;
        let admin_note = note.clone().or(row.admin_note.clone());
        update!(row {
            status: status,
            admin_note: admin_note
        })
        .await?;
        admin::record(
            admin_user,
            Some(row.shop_id),
            "admin.standee_status",
            "standee",
            id,
            Some(json!({ "from": from.key(), "to": status.key(), "note": note })),
        )
        .await?;
        Ok(Some(Ok(())))
    })
    .await
}
