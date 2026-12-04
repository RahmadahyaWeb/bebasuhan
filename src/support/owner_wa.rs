use laravel::model::update;
use laravel::time::ToSpan;

use crate::models::Shop;

pub fn new_owner_code(slug: &str, digits: u16) -> String {
    format!("{slug}-{:04}", digits % 10_000)
}

pub fn owner_opt_in_link(janjiyan_number: &str, code: &str) -> String {
    format!("https://wa.me/{janjiyan_number}?text=daftar%20{code}")
}

pub fn mask_phone(phone: &str) -> String {
    if phone.len() <= 7 {
        return phone.to_owned();
    }
    let prefix = &phone[..5];
    let suffix = &phone[phone.len() - 4..];
    format!("+{prefix}••••{suffix}")
}

/// Return the shop's active owner opt-in code (reusing it if > 1 hour remains), or generate a new 24-hour code.
pub async fn ensure_owner_wa_code(shop: &mut Shop) -> laravel::Result<String> {
    let now = laravel::now();
    let reuse_cutoff: laravel::time::Timestamp = (now.clone() + 1.hours()).into();
    if let (Some(code), Some(expires_at)) = (&shop.owner_wa_code, shop.owner_wa_code_expires_at)
        && expires_at > reuse_cutoff
    {
        return Ok(code.clone());
    }

    let digits = (laravel::str::uuid().as_u128() % 10_000) as u16;
    let code = new_owner_code(&shop.slug, digits);
    let expires_at = now + 24.hours();

    update!(shop {
        owner_wa_code: &code,
        owner_wa_code_expires_at: expires_at,
    })
    .await?;

    Ok(code)
}
