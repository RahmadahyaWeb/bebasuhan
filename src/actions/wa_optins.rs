use laravel::db::{self, values};
use laravel::model::{create, update};
use laravel::time::Timestamp;

use crate::models::{Customer, Order, Plan, Shop, WaOptin, WaOptinStatus};
use crate::support::shop_rules::normalize_whatsapp;

pub async fn is_customer_opted_in(
    shop_id: u64,
    raw_phone: &str,
    min_updated_at: Option<Timestamp>,
) -> laravel::Result<bool> {
    let Some(phone) = normalize_whatsapp(raw_phone) else {
        return Ok(false);
    };

    let mut query = WaOptin::query()
        .filter(WaOptin::shop_id.eq(shop_id) & WaOptin::phone.eq(&phone) & WaOptin::status.eq(WaOptinStatus::Aktif));
    if let Some(min_ts) = min_updated_at {
        query = query.filter(WaOptin::updated_at.ge(min_ts));
    }

    query.exists().await
}

pub async fn upsert_customer_optin(
    shop_id: u64,
    raw_phone: &str,
    status: WaOptinStatus,
    source_order_id: Option<u64>,
) -> laravel::Result<()> {
    let Some(phone) = normalize_whatsapp(raw_phone) else {
        return Err(laravel::Error::msg("Nomor WA tidak valid untuk opt-in"));
    };

    let now: Timestamp = laravel::now().into();
    let status_str = match status {
        WaOptinStatus::Aktif => "aktif",
        WaOptinStatus::Berhenti => "berhenti",
    };

    if let Some(order_id) = source_order_id {
        db::table("wa_optins")
            .upsert(
                [values! {
                    shop_id: shop_id,
                    phone: phone,
                    status: status_str,
                    source_order_id: order_id,
                    updated_at: now,
                }],
                ["shop_id", "phone"],
                ["status", "source_order_id", "updated_at"],
            )
            .await?;
    } else {
        db::table("wa_optins")
            .upsert(
                [values! {
                    shop_id: shop_id,
                    phone: phone,
                    status: status_str,
                    source_order_id: None::<u64>,
                    updated_at: now,
                }],
                ["shop_id", "phone"],
                ["status", "updated_at"],
            )
            .await?;
    }

    Ok(())
}

pub async fn stop_customer_optins(raw_phone: &str) -> laravel::Result<usize> {
    let Some(phone) = normalize_whatsapp(raw_phone) else {
        return Ok(0);
    };

    let existing = WaOptin::query()
        .filter(WaOptin::phone.eq(&phone) & WaOptin::status.eq(WaOptinStatus::Aktif))
        .get()
        .await?;

    if existing.is_empty() {
        return Ok(0);
    }

    let now: Timestamp = laravel::now().into();
    let ids: Vec<u64> = existing.iter().map(|r| r.id).collect();
    let count = ids.len();

    WaOptin::query()
        .filter(WaOptin::id.is_in(ids))
        .update()
        .status(WaOptinStatus::Berhenti)
        .updated_at(now)
        .await?;

    Ok(count)
}

pub async fn resume_customer_optins(raw_phone: &str) -> laravel::Result<(usize, Option<u64>)> {
    let Some(phone) = normalize_whatsapp(raw_phone) else {
        return Ok((0, None));
    };

    let now: Timestamp = laravel::now().into();
    let existing = WaOptin::query()
        .with(WaOptin::shop)
        .filter(WaOptin::phone.eq(&phone))
        .order_by(WaOptin::updated_at.desc())
        .order_by(WaOptin::id.desc())
        .get()
        .await?;

    let pro_rows: Vec<WaOptin> = existing.into_iter().filter(|row| row.shop.plan == Plan::Pro).collect();

    if !pro_rows.is_empty() {
        let first_shop_id = pro_rows[0].shop_id;
        let count = pro_rows.len();
        for mut row in pro_rows {
            update!(row {
                status: WaOptinStatus::Aktif,
                updated_at: now,
            })
            .await?;
        }
        return Ok((count, Some(first_shop_id)));
    }

    // Fallback: if the customer has an existing order at a Pro shop, activate opt-in for their latest Pro shop.
    let customer_ids: Vec<u64> = Customer::query()
        .filter(Customer::phone.eq(&phone))
        .pluck(Customer::id)
        .await?;

    if customer_ids.is_empty() {
        return Ok((0, None));
    }

    let orders = Order::query()
        .with(Order::shop)
        .filter(Order::customer_id.is_in(customer_ids))
        .order_by(Order::created_at.desc())
        .order_by(Order::id.desc())
        .limit(20)
        .get()
        .await?;

    let Some(latest_pro) = orders.into_iter().find(|o| o.shop.plan == Plan::Pro) else {
        return Ok((0, None));
    };

    let _ = Shop::find(latest_pro.shop_id).await?;
    create!(WaOptin {
        shop_id: latest_pro.shop_id,
        phone,
        status: WaOptinStatus::Aktif,
        source_order_id: Some(latest_pro.id),
        updated_at: now,
    })
    .await?;

    Ok((1, Some(latest_pro.shop_id)))
}
