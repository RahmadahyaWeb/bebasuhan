use laravel::db;
use laravel::model::update;
use laravel::time::Timestamp;

use crate::actions::wa::{self, EnqueueWaInput};
use crate::models::{DeliveryKind, Order, Shop, WaMessage, WaMessageKind};
use crate::support::format::rupiah;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OwnerOptInOutcome {
    Ok { shop_id: u64, shop_name: String },
    NotFound,
    Expired { shop_id: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnerProEvent {
    Activated,
    Expiring7d,
    Expiring1d,
}

/// Processes `daftar <shop-code>` from an owner's phone (PRD C4, T4.04).
/// Only accepts an exact, unexpired `owner_wa_code` and clears it immediately so each code is single-use.
pub async fn handle_owner_opt_in(sender_phone: &str, raw_code: &str) -> laravel::Result<OwnerOptInOutcome> {
    let code = raw_code.trim().to_ascii_lowercase();
    if code.is_empty() {
        wa::enqueue(EnqueueWaInput {
            shop_id: None,
            order_id: None,
            to_phone: sender_phone.to_owned(),
            kind: WaMessageKind::BotReply,
            body: "Format tidak valid. Kirim: daftar <kode toko> dari tombol di halaman Kabar WA.".to_owned(),
        })
        .await?;
        return Ok(OwnerOptInOutcome::NotFound);
    }

    let now: Timestamp = laravel::now().into();

    db::transaction(async |_| {
        // Store and compare owner_wa_code case-insensitively.
        let Some(mut shop) = Shop::query()
            .filter(db::raw!("lower(owner_wa_code) = {code}"))
            .lock_for_update()
            .first()
            .await?
        else {
            wa::enqueue(EnqueueWaInput {
                shop_id: None,
                order_id: None,
                to_phone: sender_phone.to_owned(),
                kind: WaMessageKind::BotReply,
                body: "Kode toko tidak ditemukan atau sudah dipakai. Buka lagi halaman Kabar WA di dashboard lalu tekan Buka WhatsApp.".to_owned(),
            })
            .await?;
            return Ok(OwnerOptInOutcome::NotFound);
        };

        let expired = shop
            .owner_wa_code_expires_at
            .is_none_or(|expires_at| expires_at <= now);

        if expired {
            wa::enqueue(EnqueueWaInput {
                shop_id: Some(shop.id),
                order_id: None,
                to_phone: sender_phone.to_owned(),
                kind: WaMessageKind::BotReply,
                body: format!(
                    "Kode untuk toko {} sudah kedaluwarsa. Buka lagi halaman Kabar WA di dashboard untuk kode baru.",
                    shop.name
                ),
            })
            .await?;
            return Ok(OwnerOptInOutcome::Expired { shop_id: shop.id });
        }

        let shop_id = shop.id;
        let shop_name = shop.name.clone();

        update!(shop {
            owner_wa_phone: Some(sender_phone.to_owned()),
            owner_wa_code: None::<String>,
            owner_wa_code_expires_at: None::<Timestamp>,
        })
        .await?;

        wa::enqueue(EnqueueWaInput {
            shop_id: Some(shop_id),
            order_id: None,
            to_phone: sender_phone.to_owned(),
            kind: WaMessageKind::BotReply,
            body: format!(
                "Kabar WA untuk toko {shop_name} sudah aktif. Order online baru, bukti bayar, dan klaim garansi akan dikirim ke nomor ini."
            ),
        })
        .await?;

        Ok(OwnerOptInOutcome::Ok { shop_id, shop_name })
    })
    .await
}

pub async fn notify_owner_new_online_order(
    shop: &Shop,
    order: &Order,
    customer_name: &str,
    pair_count: usize,
) -> laravel::Result<Option<WaMessage>> {
    let Some(ref phone) = shop.owner_wa_phone else {
        return Ok(None);
    };

    let delivery_label = if order.delivery == DeliveryKind::Pickup {
        "Pickup"
    } else {
        "Antar sendiri"
    };
    let body = [
        format!("Order online baru di {}", shop.name),
        format!("Kode: {}", order.code),
        format!("Pelanggan: {customer_name} ({pair_count} pasang, {delivery_label})"),
        format!("Total sementara: {}", rupiah(i64::from(order.total))),
        "Buka dashboard Order masuk untuk terima atau tolak.".to_owned(),
    ]
    .join("\n");

    let msg = wa::enqueue(EnqueueWaInput {
        shop_id: Some(shop.id),
        order_id: Some(order.id),
        to_phone: phone.clone(),
        body,
        kind: WaMessageKind::OwnerNotice,
    })
    .await?;

    Ok(Some(msg))
}

pub async fn notify_owner_payment_proof(
    shop: &Shop,
    order: &Order,
    customer_name: &str,
) -> laravel::Result<Option<WaMessage>> {
    let Some(ref phone) = shop.owner_wa_phone else {
        return Ok(None);
    };

    let body = [
        format!("Bukti bayar masuk di {}", shop.name),
        format!("Kode: {}", order.code),
        format!("Pelanggan: {customer_name}"),
        format!("Nominal diharapkan: {}", rupiah(i64::from(order.total))),
        "Cek mutasi lalu konfirmasi Lunas di dashboard Pembayaran.".to_owned(),
    ]
    .join("\n");

    let msg = wa::enqueue(EnqueueWaInput {
        shop_id: Some(shop.id),
        order_id: Some(order.id),
        to_phone: phone.clone(),
        body,
        kind: WaMessageKind::OwnerNotice,
    })
    .await?;

    Ok(Some(msg))
}

/// Ready-to-use helper for warranty claim notices (T5.04).
pub async fn notify_owner_warranty_claim(
    shop_id: u64,
    order_id: u64,
    order_code: &str,
    customer_name: &str,
    reason: &str,
) -> laravel::Result<Option<WaMessage>> {
    let Some(shop) = Shop::find(shop_id).await? else {
        return Ok(None);
    };
    let Some(ref phone) = shop.owner_wa_phone else {
        return Ok(None);
    };

    let trimmed_reason: String = reason.trim().chars().take(180).collect();
    let body = [
        format!("Klaim garansi baru di {}", shop.name),
        format!("Order: {order_code} ({customer_name})"),
        format!("Alasan: {trimmed_reason}"),
        "Cek detail klaim di dashboard.".to_owned(),
    ]
    .join("\n");

    let msg = wa::enqueue(EnqueueWaInput {
        shop_id: Some(shop.id),
        order_id: Some(order_id),
        to_phone: phone.clone(),
        body,
        kind: WaMessageKind::OwnerNotice,
    })
    .await?;

    Ok(Some(msg))
}

/// Ready-to-use helper for Pro subscription notices to owner (T7.02–T7.04).
pub async fn notify_owner_pro_notice(
    shop_id: u64,
    event: OwnerProEvent,
    expires_label: &str,
) -> laravel::Result<Option<WaMessage>> {
    let Some(shop) = Shop::find(shop_id).await? else {
        return Ok(None);
    };
    let Some(ref phone) = shop.owner_wa_phone else {
        return Ok(None);
    };

    let body = match event {
        OwnerProEvent::Activated => {
            format!("Langganan Pro untuk {} sudah aktif sampai {expires_label}.", shop.name)
        }
        OwnerProEvent::Expiring7d => format!(
            "Pengingat: masa aktif Pro untuk {} berakhir 7 hari lagi ({expires_label}).",
            shop.name
        ),
        OwnerProEvent::Expiring1d => format!(
            "Pengingat: masa aktif Pro untuk {} berakhir besok ({expires_label}).",
            shop.name
        ),
    };

    let msg = wa::enqueue(EnqueueWaInput {
        shop_id: Some(shop.id),
        order_id: None,
        to_phone: phone.clone(),
        body,
        kind: WaMessageKind::OwnerNotice,
    })
    .await?;

    Ok(Some(msg))
}
