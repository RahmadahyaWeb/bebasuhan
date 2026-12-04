use serde::Serialize;

use crate::models::{DeliveryKind, Order, OrderItem, PayStatus, Shop};
use crate::support::format::{format_date_id, format_datetime_tz};
use crate::support::order_rules::{ItemServiceSnapshot, slot_label};
use crate::support::order_status::{ResolvedStage, label_of};
use crate::support::privacy::{first_name, mask_address};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ReceiptAudience {
    Public,
    Staff,
}

#[derive(Serialize)]
pub struct ReceiptItemView {
    pub pair_no: i32,
    pub price: i32,
    pub condition_note: Option<String>,
    pub services: Vec<ItemServiceSnapshot>,
}

#[derive(Serialize)]
pub struct ReceiptOrderView {
    pub code: String,
    pub status_label: String,
    pub pay_status_label: &'static str,
    pub is_paid: bool,
    pub created_at_label: String,
    pub est_ready_text: String,
    pub paid_at_label: Option<String>,
    pub customer_name: String,
    pub customer_phone_display: Option<String>,
    pub is_pickup: bool,
    pub delivery_label: String,
    pub pickup_zone_name: Option<String>,
    pub pickup_date_label: Option<String>,
    pub pickup_slot_label: Option<String>,
    pub address: Option<String>,
    pub customer_note: Option<String>,
    pub subtotal: i32,
    pub price_note: Option<String>,
    pub discount: i32,
    pub voucher_code: Option<String>,
    pub pickup_fee: i32,
    pub storage_fee: i32,
    pub total: i32,
}

#[derive(Serialize)]
pub struct ReceiptPageData {
    pub shop_name: String,
    pub branch_name: String,
    pub show_branch_name: bool,
    pub branch_address: Option<String>,
    pub branch_whatsapp_display: Option<String>,
    pub accent_color: Option<String>,
    pub back_href: String,
    pub back_label: &'static str,
    pub wa_opt_in_href: Option<String>,
    pub order: ReceiptOrderView,
    pub items: Vec<ReceiptItemView>,
}

fn format_phone_display(phone: &str) -> String {
    if let Some(rest) = phone.strip_prefix("62") {
        format!("0{rest}")
    } else {
        phone.to_owned()
    }
}

pub fn build_receipt_data(
    shop: &Shop,
    order: &Order,
    raw_items: &[OrderItem],
    stages: &[ResolvedStage],
    audience: ReceiptAudience,
) -> ReceiptPageData {
    let branch = &order.branch;
    let mut sorted_items = raw_items.to_vec();
    sorted_items.sort_by_key(|i| i.pair_no);

    let items = sorted_items
        .into_iter()
        .map(|it| ReceiptItemView {
            pair_no: it.pair_no,
            price: it.price,
            condition_note: it.condition_note,
            services: it.services.0,
        })
        .collect();

    let show_branch_name =
        !branch.name.trim().is_empty() && branch.name.trim().to_lowercase() != shop.name.trim().to_lowercase();

    let est_ready_text = if let Some(d) = order.est_ready_date {
        format_date_id(d)
    } else if order.est_days > 0 {
        format!("{} hari setelah diterima", order.est_days)
    } else {
        "Menunggu konfirmasi".to_owned()
    };

    let is_pickup = order.delivery == DeliveryKind::Pickup;
    let delivery_label = if is_pickup {
        match order.pickup_zone_name.as_deref() {
            Some(zone) if !zone.is_empty() => format!("Pickup · {zone}"),
            _ => "Pickup".to_owned(),
        }
    } else {
        "Antar sendiri ke toko".to_owned()
    };

    let (accent_color, customer_name, customer_phone_display, address, customer_note, back_href, back_label) =
        match audience {
            ReceiptAudience::Public => (
                Some(shop.accent_color.clone()),
                first_name(&order.customer.name),
                None,
                order
                    .pickup_address
                    .as_deref()
                    .map(mask_address)
                    .filter(|s| !s.is_empty()),
                None,
                format!("/t/{}", order.track_token),
                "Kembali ke lacak order",
            ),
            ReceiptAudience::Staff => (
                None,
                order.customer.name.clone(),
                Some(format_phone_display(&order.customer.phone)),
                order.pickup_address.clone(),
                order.customer_note.clone(),
                format!("/order/{}", order.id),
                "Kembali ke detail order",
            ),
        };

    ReceiptPageData {
        shop_name: shop.name.clone(),
        branch_name: branch.name.clone(),
        show_branch_name,
        branch_address: branch.address.clone(),
        branch_whatsapp_display: branch.whatsapp.as_deref().map(format_phone_display),
        accent_color,
        back_href,
        back_label,
        wa_opt_in_href: None,
        order: ReceiptOrderView {
            code: order.code.clone(),
            status_label: label_of(stages, order.status),
            pay_status_label: order.pay_status.label(),
            is_paid: order.pay_status == PayStatus::Lunas,
            created_at_label: format_datetime_tz(order.created_at, &shop.timezone),
            est_ready_text,
            paid_at_label: order.paid_at.map(|ts| format_datetime_tz(ts, &shop.timezone)),
            customer_name,
            customer_phone_display,
            is_pickup,
            delivery_label,
            pickup_zone_name: order.pickup_zone_name.clone(),
            pickup_date_label: order.pickup_date.map(format_date_id),
            pickup_slot_label: order.pickup_slot.as_deref().map(slot_label),
            address,
            customer_note,
            subtotal: order.subtotal,
            price_note: order.price_note.clone(),
            discount: order.discount,
            voucher_code: order.voucher_code.clone(),
            pickup_fee: order.pickup_fee,
            storage_fee: order.storage_fee,
            total: order.total,
        },
        items,
    }
}
