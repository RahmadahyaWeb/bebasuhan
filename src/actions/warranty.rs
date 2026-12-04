use laravel::db::{self, Json};
use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};

use crate::actions::orders::{NewOrderParams, insert_order_with_unique_codes};
use crate::actions::wa_owner;
use crate::models::{
    DeliveryKind, Order, OrderItem, OrderPhoto, OrderPhotoKind, OrderSource, OrderStatusLog, PayStatus, Shop,
    WarrantyClaim, WarrantyClaimStatus,
};
use crate::support::order_code::is_valid_track_token;
use crate::support::order_rules::ItemServiceSnapshot;
use crate::support::order_status::OrderStatus;

#[derive(Clone, Debug)]
pub struct WarrantyWindow {
    pub enabled: bool,
    pub active: bool,
    pub days: i32,
    pub expires_at: Option<Timestamp>,
}

/// Warranty applies to finished, non-warranty orders of Pro shops for `warranty_days` after completion (PRD B4).
pub fn warranty_window(shop: &Shop, order: &Order, completed_at: Option<Timestamp>, now: Timestamp) -> WarrantyWindow {
    let days = shop.warranty_days.max(0);
    let enabled = shop.is_pro() && days > 0 && order.parent_order_id.is_none();
    let Some(done) = completed_at.filter(|_| enabled && order.status == OrderStatus::Selesai) else {
        return WarrantyWindow {
            enabled,
            active: false,
            days,
            expires_at: None,
        };
    };
    let expires_at = done + (24 * i64::from(days)).hours();
    WarrantyWindow {
        enabled,
        active: now <= expires_at,
        days,
        expires_at: Some(expires_at),
    }
}

/// `completed_at` with the Next.js fallbacks for rows finished before the column existed.
pub async fn completed_at_of(order: &Order) -> laravel::Result<Timestamp> {
    if let Some(ts) = order.completed_at {
        return Ok(ts);
    }
    let logged = OrderStatusLog::query()
        .filter(OrderStatusLog::order_id.eq(order.id) & OrderStatusLog::to_status.eq(OrderStatus::Selesai))
        .order_by(OrderStatusLog::created_at.desc())
        .order_by(OrderStatusLog::id.desc())
        .value(OrderStatusLog::created_at)
        .await?;
    Ok(logged.unwrap_or(order.updated_at))
}

pub struct ClaimInput {
    pub item_id: Option<u64>,
    pub reason: String,
    pub photo_path: Option<String>,
}

pub async fn submit_claim(shop: &Shop, track_token: &str, input: ClaimInput) -> laravel::Result<Result<Order, String>> {
    if !is_valid_track_token(track_token) {
        return Ok(Err("Link lacak tidak valid.".to_owned()));
    }
    let reason = input.reason.trim().to_owned();
    if !(5..=500).contains(&reason.chars().count()) {
        return Ok(Err("Tulis alasan klaim garansi (5 sampai 500 karakter).".to_owned()));
    }

    db::transaction(async |_| {
        let Some(source) = Order::query()
            .with(Order::customer)
            .with(Order::branch)
            .filter(Order::shop_id.eq(shop.id) & Order::track_token.eq(track_token))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(Err("Order tidak ditemukan.".to_owned()));
        };
        if !shop.is_pro() {
            return Ok(Err("Fitur klaim garansi hanya tersedia untuk toko Pro.".to_owned()));
        }
        if shop.warranty_days <= 0 {
            return Ok(Err("Toko belum mengaktifkan masa garansi.".to_owned()));
        }
        if source.parent_order_id.is_some() {
            return Ok(Err("Order garansi tidak bisa diklaim garansi kembali.".to_owned()));
        }
        if source.status != OrderStatus::Selesai {
            return Ok(Err(
                "Klaim garansi hanya bisa diajukan setelah order selesai.".to_owned()
            ));
        }
        let now: Timestamp = laravel::now().into();
        let completed_at = completed_at_of(&source).await?;
        if !warranty_window(shop, &source, Some(completed_at), now).active {
            return Ok(Err("Masa garansi untuk order ini sudah berakhir.".to_owned()));
        }

        let source_items = OrderItem::query()
            .filter(OrderItem::shop_id.eq(shop.id) & OrderItem::order_id.eq(source.id))
            .order_by(OrderItem::pair_no.asc())
            .get()
            .await?;
        let to_copy: Vec<&OrderItem> = match input.item_id {
            Some(id) => match source_items.iter().find(|i| i.id == id) {
                Some(item) => vec![item],
                None => return Ok(Err("Pasang sepatu tidak ditemukan di order ini.".to_owned())),
            },
            None => source_items.iter().collect(),
        };

        let note: String = format!("Klaim garansi dari {}: {reason}", source.code)
            .chars()
            .take(500)
            .collect();
        let mut warranty_order = insert_order_with_unique_codes(
            shop,
            &source.branch,
            &source.customer,
            NewOrderParams {
                source: OrderSource::Online,
                status: OrderStatus::MenungguKonfirmasi,
                delivery: DeliveryKind::AntarSendiri,
                pickup_address: None,
                pickup_zone_id: None,
                pickup_zone_name: None,
                pickup_date: None,
                pickup_slot: None,
                customer_note: Some(note),
                subtotal: 0,
                pickup_fee: 0,
                discount: 0,
                total: 0,
                est_days: 0,
                est_ready_date: None,
                voucher_id: None,
                voucher_code: None,
                created_by: None,
            },
        )
        .await?;
        update!(warranty_order {
            pay_status: PayStatus::Lunas,
            paid_at: Some(now),
            price_note: Some(format!("Garansi dari {}", source.code)),
            parent_order_id: Some(source.id),
        })
        .await?;

        let condition: String = format!("Garansi: {reason}").chars().take(255).collect();
        let mut first_item: Option<OrderItem> = None;
        for (idx, src) in to_copy.iter().enumerate() {
            let services: Vec<ItemServiceSnapshot> = src
                .services
                .0
                .iter()
                .map(|s| ItemServiceSnapshot {
                    service_id: s.service_id,
                    name: format!("{} (Garansi)", s.name).chars().take(100).collect(),
                    price: 0,
                    est_days: s.est_days,
                })
                .collect();
            let item = create!(OrderItem {
                shop: shop,
                order: &warranty_order,
                pair_no: (idx + 1) as i32,
                services: Json(services),
                price: 0,
                condition_note: Some(condition.clone()),
            })
            .await?;
            first_item.get_or_insert(item);
        }
        if let (Some(path), Some(item)) = (&input.photo_path, &first_item) {
            create!(OrderPhoto {
                shop: shop,
                order: &warranty_order,
                item: item,
                kind: OrderPhotoKind::Before,
                path: path.clone(),
                created_at: laravel::now(),
            })
            .await?;
        }
        create!(OrderStatusLog {
            shop: shop,
            order: &warranty_order,
            from_status: None::<OrderStatus>,
            to_status: OrderStatus::MenungguKonfirmasi,
            note: Some(format!("Klaim garansi dari order {}", source.code)),
            user_id: None::<u64>,
            created_at: laravel::now(),
        })
        .await?;
        create!(WarrantyClaim {
            shop: shop,
            source_order: &source,
            warranty_order: &warranty_order,
            item_id: input.item_id,
            reason: reason.clone(),
            photo_path: input.photo_path.clone(),
            status: WarrantyClaimStatus::Baru,
            created_at: laravel::now(),
        })
        .await?;
        wa_owner::notify_owner_warranty_claim(
            shop.id,
            warranty_order.id,
            &warranty_order.code,
            &source.customer.name,
            &reason,
        )
        .await?;

        Ok(Ok(warranty_order))
    })
    .await
}
