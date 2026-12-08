use laravel::db::{self, Json};
use laravel::http::StatusCode;
use laravel::model::{create, update};
use laravel::time::Timestamp;
use laravel::time::civil::Date;

use crate::actions::quota::{self, QuotaFullError};
use crate::actions::{audit, customers, loyalty, wa_customer, wa_owner};
use crate::models::{
    Branch, Customer, DeliveryKind, Order, OrderItem, OrderPhoto, OrderPhotoKind, OrderSource, OrderStatusLog,
    PickupZone, Plan, Service, Shop, Voucher, VoucherRedemption,
};
use crate::support::format::{add_days, rupiah, today_in};
use crate::support::order_code::{new_order_code, new_track_token};
use crate::support::order_rules::{PricedOrder, compute_voucher_discount, order_total};
use crate::support::order_status::{OrderStatus, load_shop_stages};
use crate::support::segments::Segment;
use crate::support::tenant::ShopScope;
use crate::support::wa_templates::CustomerNoticeEvent;

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct VoucherRejectedError(pub String);

/// Why a new order was refused without saving anything.
#[derive(Debug)]
pub enum OrderRejected {
    Voucher(String),
    QuotaFull,
}

fn rejection(result: laravel::Result<Order>) -> laravel::Result<Result<Order, OrderRejected>> {
    match result {
        Ok(order) => Ok(Ok(order)),
        Err(err) => {
            if let Some(rejected) = err.downcast_ref::<VoucherRejectedError>() {
                Ok(Err(OrderRejected::Voucher(rejected.0.clone())))
            } else if err.downcast_ref::<QuotaFullError>().is_some() {
                Ok(Err(OrderRejected::QuotaFull))
            } else {
                Err(err)
            }
        }
    }
}

pub struct OnlineOrderInput {
    pub priced: PricedOrder,
    pub delivery: DeliveryKind,
    pub pickup_address: Option<String>,
    pub pickup_zone: Option<PickupZone>,
    pub pickup_date: Option<Date>,
    pub pickup_slot: Option<String>,
    pub customer_name: String,
    pub customer_phone: String,
    pub customer_note: Option<String>,
    pub voucher_code: Option<String>,
}

pub struct StaffOrderInput {
    pub priced: PricedOrder,
    pub before_photos: Vec<Option<String>>,
    pub branch: Branch,
    pub customer_name: String,
    pub customer_phone: String,
    pub customer_note: Option<String>,
    pub voucher_code: Option<String>,
}

pub struct PriceAdjustment {
    pub subtotal: i32,
    pub reason: String,
}

pub async fn preview_voucher(
    shop: &Shop,
    raw_code: &str,
    subtotal: i32,
    phone: Option<&str>,
) -> laravel::Result<Result<(String, i32), String>> {
    let customer_id = if let Some(p) = phone {
        Customer::query()
            .filter(Customer::shop_id.eq(shop.id) & Customer::phone.eq(p) & Customer::anonymized_at.is_null())
            .value(Customer::id)
            .await?
    } else {
        None
    };

    match check_voucher(shop, raw_code, subtotal, customer_id, false).await? {
        Ok((voucher, discount)) => Ok(Ok((voucher.code, discount))),
        Err(msg) => Ok(Err(msg)),
    }
}

pub async fn create_online_order(
    shop: &Shop,
    branch: &Branch,
    input: OnlineOrderInput,
) -> laravel::Result<Result<Order, OrderRejected>> {
    let pickup_fee = input.pickup_zone.as_ref().map_or(0, |z| {
        if input.delivery == DeliveryKind::Pickup {
            z.fee
        } else {
            0
        }
    });

    quota::ensure_row(shop, branch.id).await?;
    let result = db::transaction(async |_| {
        quota::take(shop, branch.id).await?;
        let customer = upsert_customer(shop, &input.customer_name, &input.customer_phone).await?;

        let applied_voucher = if let Some(ref raw_code) = input.voucher_code {
            let normalized = normalize_voucher_code(raw_code);
            if !normalized.is_empty() {
                match check_voucher(shop, &normalized, input.priced.subtotal, Some(customer.id), true).await? {
                    Ok(pair) => Some(pair),
                    Err(msg) => {
                        return Err(laravel::Error::new(
                            StatusCode::UNPROCESSABLE_ENTITY,
                            VoucherRejectedError(msg),
                        ));
                    }
                }
            } else {
                None
            }
        } else {
            None
        };

        let discount = applied_voucher.as_ref().map_or(0, |(_, d)| *d);
        let total = order_total(input.priced.subtotal, pickup_fee, 0, discount);

        let order = insert_order_with_unique_codes(
            shop,
            branch,
            &customer,
            NewOrderParams {
                source: OrderSource::Online,
                status: OrderStatus::MenungguKonfirmasi,
                delivery: input.delivery,
                pickup_address: input.pickup_address.clone(),
                pickup_zone_id: input.pickup_zone.as_ref().map(|z| z.id),
                pickup_zone_name: input.pickup_zone.as_ref().map(|z| z.name.clone()),
                pickup_date: input.pickup_date,
                pickup_slot: input.pickup_slot.clone(),
                customer_note: input.customer_note.clone(),
                subtotal: input.priced.subtotal,
                pickup_fee,
                discount,
                total,
                est_days: input.priced.est_days,
                est_ready_date: None,
                voucher_id: applied_voucher.as_ref().map(|(v, _)| v.id),
                voucher_code: applied_voucher.as_ref().map(|(v, _)| v.code.clone()),
                created_by: None,
            },
        )
        .await?;

        if let Some((voucher, voucher_discount)) = applied_voucher {
            create!(VoucherRedemption {
                shop: shop,
                voucher: &voucher,
                order: &order,
                customer: &customer,
                discount: voucher_discount,
                created_at: laravel::now(),
            })
            .await?;
        }

        for (idx, item) in input.priced.items.iter().enumerate() {
            create!(OrderItem {
                shop: shop,
                order: &order,
                pair_no: (idx + 1) as i32,
                services: Json(item.services.clone()),
                price: item.price,
                condition_note: item.condition_note.clone(),
            })
            .await?;
        }

        create!(OrderStatusLog {
            shop: shop,
            order: &order,
            from_status: None::<OrderStatus>,
            to_status: OrderStatus::MenungguKonfirmasi,
            note: None::<String>,
            user_id: None::<u64>,
            created_at: laravel::now(),
        })
        .await?;

        wa_owner::notify_owner_new_online_order(shop, &order, &customer.name, input.priced.items.len()).await?;

        Ok(order)
    })
    .await;

    rejection(result)
}

pub async fn create_staff_order(
    scope: &ShopScope,
    input: StaffOrderInput,
) -> laravel::Result<Result<Order, OrderRejected>> {
    let shop = &scope.shop;
    let est_ready_date = add_days(today_in(&shop.timezone), input.priced.est_days);

    quota::ensure_row(shop, input.branch.id).await?;
    let result = db::transaction(async |_| {
        quota::take(shop, input.branch.id).await?;
        let customer = upsert_customer(shop, &input.customer_name, &input.customer_phone).await?;

        let applied_voucher = if let Some(ref raw_code) = input.voucher_code {
            let normalized = normalize_voucher_code(raw_code);
            if !normalized.is_empty() {
                match check_voucher(shop, &normalized, input.priced.subtotal, Some(customer.id), true).await? {
                    Ok(pair) => Some(pair),
                    Err(msg) => {
                        return Err(laravel::Error::new(
                            StatusCode::UNPROCESSABLE_ENTITY,
                            VoucherRejectedError(msg),
                        ));
                    }
                }
            } else {
                None
            }
        } else {
            None
        };

        let discount = applied_voucher.as_ref().map_or(0, |(_, d)| *d);
        let total = order_total(input.priced.subtotal, 0, 0, discount);

        let order = insert_order_with_unique_codes(
            shop,
            &input.branch,
            &customer,
            NewOrderParams {
                source: OrderSource::Toko,
                status: OrderStatus::Diterima,
                delivery: DeliveryKind::AntarSendiri,
                pickup_address: None,
                pickup_zone_id: None,
                pickup_zone_name: None,
                pickup_date: None,
                pickup_slot: None,
                customer_note: input.customer_note.clone(),
                subtotal: input.priced.subtotal,
                pickup_fee: 0,
                discount,
                total,
                est_days: input.priced.est_days,
                est_ready_date: Some(est_ready_date),
                voucher_id: applied_voucher.as_ref().map(|(v, _)| v.id),
                voucher_code: applied_voucher.as_ref().map(|(v, _)| v.code.clone()),
                created_by: Some(scope.user_id),
            },
        )
        .await?;

        if let Some((voucher, voucher_discount)) = applied_voucher {
            create!(VoucherRedemption {
                shop: shop,
                voucher: &voucher,
                order: &order,
                customer: &customer,
                discount: voucher_discount,
                created_at: laravel::now(),
            })
            .await?;
        }

        for (idx, item) in input.priced.items.iter().enumerate() {
            let created_item = create!(OrderItem {
                shop: shop,
                order: &order,
                pair_no: (idx + 1) as i32,
                services: Json(item.services.clone()),
                price: item.price,
                condition_note: item.condition_note.clone(),
            })
            .await?;

            if let Some(Some(photo_path)) = input.before_photos.get(idx) {
                create!(OrderPhoto {
                    shop: shop,
                    order: &order,
                    item_id: created_item.id,
                    kind: OrderPhotoKind::Before,
                    path: photo_path.clone(),
                    created_at: laravel::now(),
                })
                .await?;
            }
        }

        create!(OrderStatusLog {
            shop: shop,
            order: &order,
            from_status: None::<OrderStatus>,
            to_status: OrderStatus::Diterima,
            note: None::<String>,
            user_id: Some(scope.user_id),
            created_at: laravel::now(),
        })
        .await?;

        wa_customer::enqueue_customer_order_notice(shop.id, order.id, CustomerNoticeEvent::Diterima).await?;

        Ok(order)
    })
    .await;

    rejection(result)
}

pub async fn accept_order(
    scope: &ShopScope,
    order_id: u64,
    adjustment: Option<PriceAdjustment>,
) -> laravel::Result<bool> {
    db::transaction(async |_| {
        let mut query =
            Order::for_shop(scope).filter(Order::id.eq(order_id) & Order::status.eq(OrderStatus::MenungguKonfirmasi));
        query = query.lock_for_update();
        let Some(mut order) = query.first().await? else {
            return Ok(false);
        };

        let est_ready_date = add_days(today_in(&scope.shop.timezone), order.est_days);
        let new_subtotal = adjustment.as_ref().map_or(order.subtotal, |a| a.subtotal);
        let price_changed = new_subtotal != order.subtotal;

        let mut new_discount = order.discount;
        if price_changed && let Some(voucher_id) = order.voucher_id {
            if let Some(voucher) = Voucher::find(voucher_id).await? {
                new_discount = compute_voucher_discount(&voucher, new_subtotal);
            } else {
                new_discount = order.discount.min(new_subtotal);
            }
            VoucherRedemption::query()
                .filter(VoucherRedemption::shop_id.eq(scope.shop_id) & VoucherRedemption::order_id.eq(order.id))
                .update()
                .discount(new_discount)
                .await?;
        }

        let new_total = order_total(new_subtotal, order.pickup_fee, order.storage_fee, new_discount);
        let old_subtotal = order.subtotal;
        let price_note = if price_changed {
            adjustment.as_ref().map(|a| a.reason.clone())
        } else {
            order.price_note.clone()
        };
        let old_total = order.total;
        let adjustment_reason = adjustment.as_ref().map(|a| a.reason.clone());

        update!(order {
            status: OrderStatus::Diterima,
            est_ready_date: Some(est_ready_date),
            subtotal: new_subtotal,
            discount: new_discount,
            total: new_total,
            price_note: price_note,
        })
        .await?;

        let log_note = if price_changed {
            adjustment.map(|a| {
                let text = format!(
                    "Harga {} → {}: {}",
                    rupiah(i64::from(old_subtotal)),
                    rupiah(i64::from(new_subtotal)),
                    a.reason
                );
                text.chars().take(255).collect::<String>()
            })
        } else {
            None
        };

        create!(OrderStatusLog {
            shop: &scope.shop,
            order: &order,
            from_status: Some(OrderStatus::MenungguKonfirmasi),
            to_status: OrderStatus::Diterima,
            note: log_note,
            user_id: Some(scope.user_id),
            created_at: laravel::now(),
        })
        .await?;

        if price_changed {
            audit::record(
                scope,
                "order.price_change",
                "order",
                order.id,
                Some(serde_json::json!({
                    "code": order.code,
                    "old_subtotal": old_subtotal,
                    "new_subtotal": new_subtotal,
                    "old_total": old_total,
                    "new_total": new_total,
                    "reason": adjustment_reason,
                })),
            )
            .await?;
        }

        wa_customer::enqueue_customer_order_notice(scope.shop_id, order.id, CustomerNoticeEvent::Diterima).await?;

        Ok(true)
    })
    .await
}

pub async fn reject_order(scope: &ShopScope, order_id: u64, reason: Option<String>) -> laravel::Result<bool> {
    db::transaction(async |_| {
        let Some(mut order) = Order::for_shop(scope)
            .filter(Order::id.eq(order_id) & Order::status.eq(OrderStatus::MenungguKonfirmasi))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(false);
        };

        update!(order {
            status: OrderStatus::Ditolak,
        })
        .await?;

        create!(OrderStatusLog {
            shop: &scope.shop,
            order: &order,
            from_status: Some(OrderStatus::MenungguKonfirmasi),
            to_status: OrderStatus::Ditolak,
            note: reason.map(|r| r.chars().take(255).collect::<String>()),
            user_id: Some(scope.user_id),
            created_at: laravel::now(),
        })
        .await?;
        quota::release(&scope.shop, &order).await?;

        Ok(true)
    })
    .await
}

pub async fn update_order_statuses(
    scope: &ShopScope,
    order_ids: &[u64],
    to_status: OrderStatus,
) -> laravel::Result<Result<usize, String>> {
    if order_ids.is_empty() {
        return Ok(Err("Pilih minimal satu order.".to_owned()));
    }
    if matches!(to_status, OrderStatus::MenungguKonfirmasi | OrderStatus::Ditolak) {
        return Ok(Err("Status tujuan tidak valid.".to_owned()));
    }

    let stages = load_shop_stages(scope.shop_id).await?;
    let target_active = stages.iter().any(|s| s.key == to_status && s.active);
    if !target_active {
        return Ok(Err("Tahap status ini sedang dimatikan.".to_owned()));
    }

    let ids: Vec<u64> = order_ids.to_vec();
    let updated = db::transaction(async |_| {
        let locked = Order::for_shop(scope)
            .filter(Order::id.is_in(ids))
            .lock_for_update()
            .get()
            .await?;

        let now: Timestamp = laravel::now().into();
        let mut count = 0usize;

        for mut order in locked {
            if order.status == OrderStatus::MenungguKonfirmasi || order.status.is_closed() || order.status == to_status
            {
                continue;
            }
            let prev = order.status;
            let ready_at = if to_status == OrderStatus::SiapDiambil {
                Some(now)
            } else {
                order.ready_at
            };
            let completed_at = if to_status == OrderStatus::Selesai {
                Some(now)
            } else {
                order.completed_at
            };

            update!(order {
                status: to_status,
                ready_at,
                completed_at,
            })
            .await?;

            create!(OrderStatusLog {
                shop: &scope.shop,
                order: &order,
                from_status: Some(prev),
                to_status,
                note: None::<String>,
                user_id: Some(scope.user_id),
                created_at: now,
            })
            .await?;

            if to_status == OrderStatus::Batal {
                quota::release(&scope.shop, &order).await?;
                audit::record(
                    scope,
                    "order.cancel",
                    "order",
                    order.id,
                    Some(serde_json::json!({
                        "code": order.code,
                        "from_status": prev.key(),
                    })),
                )
                .await?;
            }

            // Award first so the Selesai notice can report the new stamp count.
            if to_status == OrderStatus::Selesai {
                loyalty::award_stamps_for_order(scope.shop_id, order.id).await?;
            }
            if let Some(event) = CustomerNoticeEvent::from_order_status(to_status) {
                wa_customer::enqueue_customer_order_notice(scope.shop_id, order.id, event).await?;
            }

            count += 1;
        }

        Ok(count)
    })
    .await?;

    Ok(Ok(updated))
}

pub(crate) struct NewOrderParams {
    pub(crate) source: OrderSource,
    pub(crate) status: OrderStatus,
    pub(crate) delivery: DeliveryKind,
    pub(crate) pickup_address: Option<String>,
    pub(crate) pickup_zone_id: Option<u64>,
    pub(crate) pickup_zone_name: Option<String>,
    pub(crate) pickup_date: Option<Date>,
    pub(crate) pickup_slot: Option<String>,
    pub(crate) customer_note: Option<String>,
    pub(crate) subtotal: i32,
    pub(crate) pickup_fee: i32,
    pub(crate) discount: i32,
    pub(crate) total: i32,
    pub(crate) est_days: i32,
    pub(crate) est_ready_date: Option<Date>,
    pub(crate) voucher_id: Option<u64>,
    pub(crate) voucher_code: Option<String>,
    pub(crate) created_by: Option<u64>,
}

pub(crate) async fn insert_order_with_unique_codes(
    shop: &Shop,
    branch: &Branch,
    customer: &Customer,
    params: NewOrderParams,
) -> laravel::Result<Order> {
    for attempt in 0..5 {
        let code = new_order_code(&shop.order_prefix);
        let track_token = new_track_token();

        let created = create!(Order {
            shop: shop,
            branch: branch,
            customer: customer,
            code,
            track_token,
            source: params.source,
            status: params.status,
            delivery: params.delivery,
            pickup_address: params.pickup_address.clone(),
            pickup_zone_id: params.pickup_zone_id,
            pickup_zone_name: params.pickup_zone_name.clone(),
            pickup_date: params.pickup_date,
            pickup_slot: params.pickup_slot.clone(),
            customer_note: params.customer_note.clone(),
            subtotal: params.subtotal,
            pickup_fee: params.pickup_fee,
            discount: params.discount,
            total: params.total,
            est_days: params.est_days,
            est_ready_date: params.est_ready_date,
            voucher_id: params.voucher_id,
            voucher_code: params.voucher_code.clone(),
            created_by: params.created_by,
        })
        .await;

        match created {
            Ok(order) => return Ok(order),
            Err(err) if db::is_unique_violation(&err) && attempt < 4 => continue,
            Err(err) => return Err(err),
        }
    }

    unreachable!("loop returns or propagates error by attempt 4")
}

async fn upsert_customer(shop: &Shop, name: &str, phone: &str) -> laravel::Result<Customer> {
    if let Some(mut existing) = Customer::query()
        .filter(Customer::shop_id.eq(shop.id) & Customer::phone.eq(phone))
        .first()
        .await?
    {
        if existing.name != name || existing.anonymized_at.is_some() {
            update!(existing {
                name,
                anonymized_at: None::<Timestamp>,
            })
            .await?;
        }
        return Ok(existing);
    }

    create!(Customer {
        shop: shop,
        name,
        phone,
    })
    .await
}

/// `^[A-Z0-9-]{3,30}$`, checked after normalizing.
pub fn is_valid_voucher_code(code: &str) -> bool {
    (3..=30).contains(&code.len())
        && code
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-')
}

pub fn normalize_voucher_code(raw: &str) -> String {
    raw.trim()
        .to_ascii_uppercase()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect()
}

/// All voucher checks in one place so the order transaction and the preview agree (PRD E4, 4.3 #3).
/// Inside an order transaction pass `lock` so two orders cannot both take the last use of a voucher.
pub(crate) async fn check_voucher(
    shop: &Shop,
    raw_code: &str,
    subtotal: i32,
    customer_id: Option<u64>,
    lock: bool,
) -> laravel::Result<Result<(Voucher, i32), String>> {
    let code = normalize_voucher_code(raw_code);
    if !is_valid_voucher_code(&code) {
        return Ok(Err("Kode voucher tidak dikenal.".to_owned()));
    }
    if shop.plan != Plan::Pro {
        return Ok(Err("Toko ini belum memakai voucher.".to_owned()));
    }
    let shop_id = shop.id;
    let mut query = Voucher::query().filter(Voucher::shop_id.eq(shop_id) & Voucher::code.eq(&code));
    if lock {
        query = query.lock_for_update();
    }
    let Some(voucher) = query.first().await? else {
        return Ok(Err("Kode voucher tidak dikenal.".to_owned()));
    };

    if !voucher.active {
        return Ok(Err("Voucher ini sudah tidak aktif.".to_owned()));
    }

    let now: Timestamp = laravel::now().into();
    if let Some(starts_at) = voucher.starts_at
        && now < starts_at
    {
        return Ok(Err("Voucher ini belum bisa dipakai.".to_owned()));
    }
    if let Some(expires_at) = voucher.expires_at
        && now >= expires_at
    {
        return Ok(Err("Voucher ini sudah kedaluwarsa.".to_owned()));
    }

    if let Some(target_customer_id) = voucher.customer_id
        && Some(target_customer_id) != customer_id
    {
        return Ok(Err("Voucher ini khusus untuk pelanggan lain.".to_owned()));
    }

    if let Some(segment) = voucher.segment.as_deref().and_then(Segment::parse) {
        let row = match customer_id {
            Some(cid) => customers::customer_stats_for_shop(shop_id)
                .await?
                .into_iter()
                .find(|c| c.id == cid),
            None => None,
        };
        let prior_orders = row.as_ref().map_or(0, |r| r.order_count);
        // A first order counts as "baru": the welcome voucher case.
        let in_segment =
            row.is_some_and(|r| r.segments.contains(&segment)) || (segment == Segment::Baru && prior_orders == 0);
        if !in_segment {
            return Ok(Err("Voucher ini khusus untuk segmen pelanggan tertentu.".to_owned()));
        }
    }

    if subtotal < voucher.min_spend {
        return Ok(Err(format!(
            "Minimum belanja {}.",
            rupiah(i64::from(voucher.min_spend))
        )));
    }

    if let Some(max_uses) = voucher.max_uses {
        let used_total = VoucherRedemption::query()
            .with(VoucherRedemption::order)
            .filter(VoucherRedemption::shop_id.eq(shop_id) & VoucherRedemption::voucher_id.eq(voucher.id))
            .get()
            .await?
            .into_iter()
            .filter(|r| !matches!(r.order.status, OrderStatus::Batal | OrderStatus::Ditolak))
            .count() as i32;

        if used_total >= max_uses {
            return Ok(Err("Kuota voucher ini sudah habis.".to_owned()));
        }
    }

    if let Some(cid) = customer_id {
        let used_by_customer = VoucherRedemption::query()
            .with(VoucherRedemption::order)
            .filter(
                VoucherRedemption::shop_id.eq(shop_id)
                    & VoucherRedemption::voucher_id.eq(voucher.id)
                    & VoucherRedemption::customer_id.eq(cid),
            )
            .get()
            .await?
            .into_iter()
            .filter(|r| !matches!(r.order.status, OrderStatus::Batal | OrderStatus::Ditolak))
            .count() as i32;

        if used_by_customer >= voucher.max_uses_per_customer {
            return Ok(Err("Kamu sudah memakai voucher ini.".to_owned()));
        }
    }

    let discount = compute_voucher_discount(&voucher, subtotal);
    if discount <= 0 {
        return Ok(Err("Voucher tidak memberi potongan untuk order ini.".to_owned()));
    }

    Ok(Ok((voucher, discount)))
}

pub struct ReorderPrefill {
    pub source_code: String,
    pub quantities: std::collections::HashMap<String, i32>,
    pub delivery: DeliveryKind,
    pub zone_id: Option<u64>,
    pub customer_first_name: String,
    pub skipped_services: usize,
}

/// "Cuci lagi" (PRD B4, Pro): rebuild the order form from a past order; services no longer sold are skipped.
pub async fn reorder_prefill(shop: &Shop, track_token: &str) -> laravel::Result<Option<ReorderPrefill>> {
    if !shop.is_pro() || !crate::support::order_code::is_valid_track_token(track_token) {
        return Ok(None);
    }
    let Some(order) = Order::query()
        .with(Order::customer)
        .filter(Order::shop_id.eq(shop.id) & Order::track_token.eq(track_token))
        .first()
        .await?
    else {
        return Ok(None);
    };
    let items = OrderItem::query()
        .filter(OrderItem::shop_id.eq(shop.id) & OrderItem::order_id.eq(order.id))
        .get()
        .await?;
    let active: std::collections::HashSet<u64> = Service::query()
        .filter(Service::shop_id.eq(shop.id) & Service::active.eq(true))
        .get()
        .await?
        .into_iter()
        .map(|s| s.id)
        .collect();
    let zones = PickupZone::active_for_shop(shop.id).get().await?;

    let mut quantities = std::collections::HashMap::new();
    let mut skipped_services = 0;
    for svc in items.iter().flat_map(|i| i.services.0.iter()) {
        if active.contains(&svc.service_id) {
            let qty = quantities.entry(svc.service_id.to_string()).or_insert(0);
            *qty = (*qty + 1).min(20);
        } else {
            skipped_services += 1;
        }
    }
    let pickup = order.delivery == DeliveryKind::Pickup && !zones.is_empty();
    let zone_id = order
        .pickup_zone_id
        .filter(|id| pickup && zones.iter().any(|z| z.id == *id));

    Ok(Some(ReorderPrefill {
        source_code: order.code.clone(),
        quantities,
        delivery: if pickup {
            DeliveryKind::Pickup
        } else {
            DeliveryKind::AntarSendiri
        },
        zone_id,
        customer_first_name: crate::support::privacy::first_name(&order.customer.name),
        skipped_services,
    }))
}
