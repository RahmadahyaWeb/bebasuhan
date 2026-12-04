use serde::Serialize;

use crate::actions::payments;
use crate::models::{DeliveryKind, Order, PayStatus, Service};
use crate::support::format::{format_datetime_tz, today_heading_id, utc_range_for_shop_today};
use crate::support::order_status::{ACTIVE_STATUSES, OrderStatus};
use crate::support::tenant::ShopScope;

#[derive(Clone, Debug, Serialize)]
pub struct DashQueueCounts {
    pub active: u64,
    pub waiting: u64,
    pub pending_payments: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct DashSetupStatus {
    pub hours: bool,
    pub services: bool,
    pub qris: bool,
    pub maps: bool,
    pub wa: bool,
    pub completed_count: usize,
    pub total_steps: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct SetupStepView {
    pub path: &'static str,
    pub label: &'static str,
}

#[derive(Clone, Debug, Serialize)]
pub struct WaitingOrderPreview {
    pub id: u64,
    pub code: String,
    pub customer_name: String,
    pub pair_count: usize,
    pub delivery: &'static str,
    pub total: i32,
    pub created_at_label: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct DashboardSummary {
    pub today_heading: String,
    pub first_name: String,
    /// `None` for staff so revenue metrics never leak to non-owners.
    pub today_paid_revenue: Option<i64>,
    pub today_paid_count: Option<usize>,
    pub today_order_count: u64,
    pub active_count: u64,
    pub ready_count: u64,
    pub waiting_count: u64,
    pub pending_payments_count: u64,
    pub action_total: u64,
    pub needs_action: bool,
    pub waiting_preview: Vec<WaitingOrderPreview>,
    pub pending_setup: Vec<SetupStepView>,
    pub completed_steps: usize,
    pub total_steps: usize,
}

pub async fn load_chrome_data(scope: &ShopScope) -> laravel::Result<(DashQueueCounts, DashSetupStatus)> {
    let active = Order::for_shop(scope)
        .filter(Order::status.is_in(ACTIVE_STATUSES.to_vec()))
        .count()
        .await?;
    let waiting = Order::for_shop(scope)
        .filter(Order::status.eq(OrderStatus::MenungguKonfirmasi))
        .count()
        .await?;
    let pending_payments = payments::count_pending_payments(scope).await?;

    let hours = scope.shop.opening_hours.is_some();
    let services = if scope.is_owner() {
        Service::for_shop(scope).exists().await?
    } else {
        true
    };
    let qris = scope.shop.qris_static.is_some();
    let maps = scope.shop.google_place_id.is_some();
    let wa = scope.shop.owner_wa_phone.is_some();

    let completed_count = 1 + [hours, services, qris, maps, wa]
        .into_iter()
        .filter(|done| *done)
        .count();

    Ok((
        DashQueueCounts {
            active,
            waiting,
            pending_payments,
        },
        DashSetupStatus {
            hours,
            services,
            qris,
            maps,
            wa,
            completed_count,
            total_steps: 6,
        },
    ))
}

pub async fn load_home_summary(
    scope: &ShopScope,
    user_name: &str,
    counts: &DashQueueCounts,
    setup: &DashSetupStatus,
) -> laravel::Result<DashboardSummary> {
    let tz = &scope.shop.timezone;
    let (start, end) = utc_range_for_shop_today(tz);

    let (today_paid_revenue, today_paid_count) = if scope.is_owner() {
        let paid_orders = Order::for_shop(scope)
            .filter(
                Order::pay_status.eq(PayStatus::Lunas)
                    & Order::paid_at.ge(start)
                    & Order::paid_at.lt(end)
                    & Order::status.is_not_in(vec![OrderStatus::Ditolak, OrderStatus::Batal]),
            )
            .get()
            .await?;
        let revenue = paid_orders.iter().map(|o| i64::from(o.total)).sum();
        (Some(revenue), Some(paid_orders.len()))
    } else {
        (None, None)
    };

    let today_order_count = Order::for_shop(scope)
        .filter(
            Order::created_at.ge(start)
                & Order::created_at.lt(end)
                & Order::status.is_not_in(vec![OrderStatus::Ditolak, OrderStatus::Batal]),
        )
        .count()
        .await?;

    let ready_count = Order::for_shop(scope)
        .filter(Order::status.is_in(vec![OrderStatus::SiapDiambil, OrderStatus::Diantar]))
        .count()
        .await?;

    let waiting_orders = if counts.waiting > 0 {
        Order::for_shop(scope)
            .with(Order::customer)
            .with(Order::items)
            .filter(Order::status.eq(OrderStatus::MenungguKonfirmasi))
            .order_by(Order::created_at.asc())
            .order_by(Order::id.asc())
            .limit(3)
            .get()
            .await?
    } else {
        Vec::new()
    };

    let waiting_preview = waiting_orders
        .into_iter()
        .map(|o| WaitingOrderPreview {
            id: o.id,
            code: o.code,
            customer_name: o.customer.name.clone(),
            pair_count: o.items.len().max(1),
            delivery: if o.delivery == DeliveryKind::Pickup {
                "pickup"
            } else {
                "antar_sendiri"
            },
            total: o.total,
            created_at_label: format_datetime_tz(o.created_at, tz),
        })
        .collect();

    let mut pending_setup = Vec::new();
    if scope.is_owner() {
        let candidates = [
            (setup.hours, "/mulai/jam", "Jam buka"),
            (setup.services, "/mulai/layanan", "Layanan & harga"),
            (setup.qris, "/mulai/qris", "QRIS bayar"),
            (setup.maps, "/mulai/maps", "Google Maps"),
            (setup.wa, "/mulai/wa", "Kabar WA"),
        ];
        for (done, path, label) in candidates {
            if !done {
                pending_setup.push(SetupStepView { path, label });
            }
        }
    }

    let first_name = user_name.split_whitespace().next().unwrap_or(user_name).to_owned();
    let action_total = counts.waiting + counts.pending_payments;

    Ok(DashboardSummary {
        today_heading: today_heading_id(tz),
        first_name,
        today_paid_revenue,
        today_paid_count,
        today_order_count,
        active_count: counts.active,
        ready_count,
        waiting_count: counts.waiting,
        pending_payments_count: counts.pending_payments,
        action_total,
        needs_action: action_total > 0,
        waiting_preview,
        pending_setup,
        completed_steps: setup.completed_count,
        total_steps: setup.total_steps,
    })
}
