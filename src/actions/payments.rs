use std::collections::HashMap;

use laravel::db;
use laravel::model::{create, update};
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::Serialize;

use crate::actions::{audit, loyalty, wa_customer, wa_owner};
use crate::models::{Customer, Order, OrderItem, PayStatus, PaymentProof, ProofStatus, Shop};
use crate::services::uploads;
use crate::support::order_code::is_valid_track_token;
use crate::support::order_status::OrderStatus;
use crate::support::tenant::ShopScope;
use crate::support::wa_templates::CustomerNoticeEvent;

#[derive(Debug)]
pub enum PaymentOutcome {
    Ok { code: String, total: i32 },
    NotFound,
    Rejected(&'static str),
}

#[derive(Clone, Debug, Serialize)]
pub struct PendingPaymentRow {
    pub order_id: u64,
    pub code: String,
    pub track_token: String,
    pub status: OrderStatus,
    pub est_ready_date: Option<Date>,
    pub total: i32,
    pub subtotal: i32,
    pub pickup_fee: i32,
    pub order_created_at: Timestamp,
    pub customer_name: String,
    pub customer_phone: String,
    pub proof_id: u64,
    pub proof_path: String,
    pub proof_uploaded_at: Timestamp,
    pub items_summary: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct UnpaidOrderRow {
    pub order_id: u64,
    pub code: String,
    pub track_token: String,
    pub status: OrderStatus,
    pub est_ready_date: Option<Date>,
    pub total: i32,
    pub created_at: Timestamp,
    pub customer_name: String,
    pub customer_phone: String,
    pub items_summary: String,
}

pub async fn submit_payment_proof(
    shop_id: u64,
    track_token: &str,
    proof_path: &str,
) -> laravel::Result<Result<PaymentProof, &'static str>> {
    if !is_valid_track_token(track_token) {
        return Ok(Err("Order tidak ditemukan."));
    }
    if !uploads::is_upload_key(proof_path) || !proof_path.starts_with("proof/") {
        return Ok(Err("File bukti pembayaran tidak valid."));
    }

    db::transaction(async |_| {
        let Some(mut order) = Order::query()
            .filter(Order::shop_id.eq(shop_id) & Order::track_token.eq(track_token))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(Err("Order tidak ditemukan."));
        };

        if matches!(order.status, OrderStatus::Ditolak | OrderStatus::Batal) {
            return Ok(Err("Order ini sudah ditutup."));
        }
        if order.pay_status == PayStatus::Lunas {
            return Ok(Err("Order ini sudah lunas."));
        }
        if order.pay_status != PayStatus::BelumBayar {
            return Ok(Err("Bukti pembayaran sudah dikirim dan sedang diperiksa toko."));
        }

        let proof = create!(PaymentProof {
            shop_id,
            order_id: order.id,
            path: proof_path.to_owned(),
            status: ProofStatus::Menunggu,
            created_at: laravel::now(),
        })
        .await?;

        update!(order {
            pay_status: PayStatus::MenungguVerifikasi,
        })
        .await?;

        if let Some(shop) = Shop::find(shop_id).await? {
            let customer_name = Customer::find(order.customer_id)
                .await?
                .map_or_else(|| "Pelanggan".to_owned(), |c| c.name);
            wa_owner::notify_owner_payment_proof(&shop, &order, &customer_name).await?;
        }

        Ok(Ok(proof))
    })
    .await
}

pub async fn latest_proof_for_order(shop_id: u64, order_id: u64) -> laravel::Result<Option<PaymentProof>> {
    PaymentProof::query()
        .filter(PaymentProof::shop_id.eq(shop_id) & PaymentProof::order_id.eq(order_id))
        .order_by(PaymentProof::created_at.desc())
        .order_by(PaymentProof::id.desc())
        .first()
        .await
}

pub async fn count_pending_payments(scope: &ShopScope) -> laravel::Result<u64> {
    Order::for_list(scope)
        .filter(
            Order::pay_status.eq(PayStatus::MenungguVerifikasi)
                & Order::status.is_not_in(vec![OrderStatus::Ditolak, OrderStatus::Batal]),
        )
        .count()
        .await
}

/// Orders waiting for payment proof verification, oldest uploaded proof first (FIFO, PRD D5).
pub async fn list_pending_payments(scope: &ShopScope, limit: u64) -> laravel::Result<Vec<PendingPaymentRow>> {
    let proofs = PaymentProof::for_shop(scope)
        .filter(PaymentProof::status.eq(ProofStatus::Menunggu))
        .order_by(PaymentProof::created_at.asc())
        .order_by(PaymentProof::id.asc())
        .limit(limit)
        .get()
        .await?;

    if proofs.is_empty() {
        return Ok(Vec::new());
    }

    let order_ids: Vec<u64> = proofs.iter().map(|p| p.order_id).collect();
    let orders = Order::for_list(scope)
        .with(Order::customer)
        .with(Order::items)
        .filter(
            Order::id.is_in(order_ids)
                & Order::pay_status.eq(PayStatus::MenungguVerifikasi)
                & Order::status.is_not_in(vec![OrderStatus::Ditolak, OrderStatus::Batal]),
        )
        .get()
        .await?;

    let by_order: HashMap<u64, Order> = orders.into_iter().map(|o| (o.id, o)).collect();
    let mut rows = Vec::with_capacity(proofs.len());

    for proof in proofs {
        let Some(order) = by_order.get(&proof.order_id) else {
            continue;
        };
        let mut items: Vec<OrderItem> = order.items.iter().cloned().collect();
        items.sort_by_key(|i| i.pair_no);
        rows.push(PendingPaymentRow {
            order_id: order.id,
            code: order.code.clone(),
            track_token: order.track_token.clone(),
            status: order.status,
            est_ready_date: order.est_ready_date,
            total: order.total,
            subtotal: order.subtotal,
            pickup_fee: order.pickup_fee,
            order_created_at: order.created_at,
            customer_name: order.customer.name.clone(),
            customer_phone: order.customer.phone.clone(),
            proof_id: proof.id,
            proof_path: proof.path,
            proof_uploaded_at: proof.created_at,
            items_summary: summarize_items(&items),
        });
    }

    Ok(rows)
}

/// Active/non-cancelled unpaid orders available for direct cash settlement.
pub async fn list_unpaid_orders(scope: &ShopScope, limit: u64) -> laravel::Result<Vec<UnpaidOrderRow>> {
    let orders = Order::for_list(scope)
        .with(Order::customer)
        .with(Order::items)
        .filter(
            Order::pay_status.eq(PayStatus::BelumBayar)
                & Order::status.is_not_in(vec![OrderStatus::Ditolak, OrderStatus::Batal]),
        )
        .order_by(Order::created_at.asc())
        .order_by(Order::id.asc())
        .limit(limit)
        .get()
        .await?;

    Ok(orders
        .into_iter()
        .map(|order| {
            let mut items: Vec<OrderItem> = order.items.iter().cloned().collect();
            items.sort_by_key(|i| i.pair_no);
            UnpaidOrderRow {
                order_id: order.id,
                code: order.code,
                track_token: order.track_token,
                status: order.status,
                est_ready_date: order.est_ready_date,
                total: order.total,
                created_at: order.created_at,
                customer_name: order.customer.name.clone(),
                customer_phone: order.customer.phone.clone(),
                items_summary: summarize_items(&items),
            }
        })
        .collect())
}

/// Path 1: Approve pending payment proof and mark order `lunas`.
pub async fn confirm_payment_proof(scope: &ShopScope, order_id: u64) -> laravel::Result<PaymentOutcome> {
    db::transaction(async |_| {
        let Some(mut order) = Order::for_shop(scope)
            .filter(Order::id.eq(order_id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(PaymentOutcome::NotFound);
        };

        if matches!(order.status, OrderStatus::Ditolak | OrderStatus::Batal) {
            return Ok(PaymentOutcome::Rejected(
                "Order yang sudah ditutup tidak bisa dikonfirmasi.",
            ));
        }
        if order.pay_status != PayStatus::MenungguVerifikasi {
            return Ok(PaymentOutcome::Rejected("Pembayaran order ini sudah diproses."));
        }

        let Some(mut proof) = PaymentProof::for_shop(scope)
            .filter(PaymentProof::order_id.eq(order.id) & PaymentProof::status.eq(ProofStatus::Menunggu))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(PaymentOutcome::Rejected("Bukti bayar yang menunggu tidak ditemukan."));
        };

        let now: Timestamp = laravel::now().into();
        update!(order {
            pay_status: PayStatus::Lunas,
            paid_at: Some(now),
        })
        .await?;

        update!(proof {
            status: ProofStatus::Disetujui,
            verified_by: Some(scope.user_id),
            verified_at: Some(now),
        })
        .await?;

        audit::record(
            scope,
            "payment.confirm",
            "order",
            order.id,
            Some(serde_json::json!({
                "code": order.code,
                "total": order.total,
                "proof_id": proof.id,
            })),
        )
        .await?;

        loyalty::award_stamps_for_order(scope.shop_id, order.id).await?;
        wa_customer::enqueue_customer_order_notice(scope.shop_id, order.id, CustomerNoticeEvent::Lunas).await?;

        Ok(PaymentOutcome::Ok {
            code: order.code,
            total: order.total,
        })
    })
    .await
}

/// Path 2: Reject pending payment proof with mandatory reason, returning order to `belum_bayar`.
pub async fn reject_payment_proof(
    scope: &ShopScope,
    order_id: u64,
    raw_reason: &str,
) -> laravel::Result<PaymentOutcome> {
    let reason = raw_reason.trim();
    let len = reason.chars().count();
    if !(3..=255).contains(&len) {
        return Ok(PaymentOutcome::Rejected(
            "Tulis alasan penolakan bukti (3 sampai 255 karakter).",
        ));
    }

    db::transaction(async |_| {
        let Some(mut order) = Order::for_shop(scope)
            .filter(Order::id.eq(order_id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(PaymentOutcome::NotFound);
        };

        if order.pay_status != PayStatus::MenungguVerifikasi {
            return Ok(PaymentOutcome::Rejected("Pembayaran order ini sudah diproses."));
        }

        let Some(mut proof) = PaymentProof::for_shop(scope)
            .filter(PaymentProof::order_id.eq(order.id) & PaymentProof::status.eq(ProofStatus::Menunggu))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(PaymentOutcome::Rejected("Bukti bayar yang menunggu tidak ditemukan."));
        };

        let now = laravel::now();
        update!(order {
            pay_status: PayStatus::BelumBayar,
        })
        .await?;

        update!(proof {
            status: ProofStatus::Ditolak,
            reject_reason: Some(reason.to_owned()),
            verified_by: Some(scope.user_id),
            verified_at: Some(now),
        })
        .await?;

        audit::record(
            scope,
            "payment.reject_proof",
            "order",
            order.id,
            Some(serde_json::json!({
                "code": order.code,
                "total": order.total,
                "proof_id": proof.id,
                "reason": reason,
            })),
        )
        .await?;

        Ok(PaymentOutcome::Ok {
            code: order.code,
            total: order.total,
        })
    })
    .await
}

/// Path 3: Direct cash settlement without proof for unpaid orders.
pub async fn confirm_cash_payment(scope: &ShopScope, order_id: u64) -> laravel::Result<PaymentOutcome> {
    db::transaction(async |_| {
        let Some(mut order) = Order::for_shop(scope)
            .filter(Order::id.eq(order_id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(PaymentOutcome::NotFound);
        };

        if matches!(order.status, OrderStatus::Ditolak | OrderStatus::Batal) {
            return Ok(PaymentOutcome::Rejected(
                "Order yang sudah ditutup tidak bisa ditandai lunas.",
            ));
        }
        if order.pay_status != PayStatus::BelumBayar {
            return Ok(PaymentOutcome::Rejected(
                "Order ini sudah lunas atau sedang menunggu verifikasi bukti.",
            ));
        }

        let now: Timestamp = laravel::now().into();
        update!(order {
            pay_status: PayStatus::Lunas,
            paid_at: Some(now),
        })
        .await?;

        audit::record(
            scope,
            "payment.confirm_cash",
            "order",
            order.id,
            Some(serde_json::json!({
                "code": order.code,
                "total": order.total,
            })),
        )
        .await?;

        loyalty::award_stamps_for_order(scope.shop_id, order.id).await?;
        wa_customer::enqueue_customer_order_notice(scope.shop_id, order.id, CustomerNoticeEvent::Lunas).await?;

        Ok(PaymentOutcome::Ok {
            code: order.code,
            total: order.total,
        })
    })
    .await
}

fn summarize_items(items: &[OrderItem]) -> String {
    if items.is_empty() {
        return "0 pasang".to_owned();
    }
    let mut parts: Vec<String> = Vec::new();
    for item in items.iter().take(2) {
        let names: Vec<&str> = item.services.iter().map(|s| s.name.as_str()).collect();
        if !names.is_empty() {
            parts.push(names.join(" + "));
        }
    }
    let extra = if items.len() > 2 {
        format!(" +{} pasang lain", items.len() - 2)
    } else {
        String::new()
    };
    if parts.is_empty() {
        format!("{} pasang", items.len())
    } else {
        format!("{} pasang ({}{})", items.len(), parts.join(", "), extra)
    }
}
