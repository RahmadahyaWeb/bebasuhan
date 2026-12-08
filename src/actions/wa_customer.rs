use crate::actions::loyalty;
use crate::actions::wa::{self, EnqueueWaInput};
use crate::actions::wa_optins;
use crate::models::{
    Customer, Order, OrderItem, PayStatus, Plan, PlatformSetting, PlatformWaTemplate, Shop, WaMessage, WaMessageKind,
};
use crate::support::order_status::OrderStatus;
use crate::support::wa_templates::{
    CustomerNoticeEvent, CustomerNoticeInput, STOP_FOOTER, build_official_notice_message, summarize_order_items,
};

pub async fn enqueue_customer_order_notice(
    shop_id: u64,
    order_id: u64,
    event: CustomerNoticeEvent,
) -> laravel::Result<Option<WaMessage>> {
    let Some(shop) = Shop::find(shop_id).await? else {
        return Ok(None);
    };

    // Automatic customer notices are strictly Pro-only (PRD 2.4, C2).
    if shop.plan != Plan::Pro {
        return Ok(None);
    }

    let Some(order) = Order::query()
        .filter(Order::shop_id.eq(shop_id) & Order::id.eq(order_id))
        .first()
        .await?
    else {
        return Ok(None);
    };

    let Some(customer) = Customer::find(order.customer_id).await? else {
        return Ok(None);
    };

    let min_optin_ts = PlatformSetting::min_optin_timestamp().await?;
    if !wa_optins::is_customer_opted_in(shop.id, &customer.phone, min_optin_ts).await? {
        return Ok(None);
    }

    let items = OrderItem::query()
        .filter(OrderItem::shop_id.eq(shop.id) & OrderItem::order_id.eq(order.id))
        .order_by(OrderItem::pair_no.asc())
        .get()
        .await?;

    let items_summary = summarize_order_items(&items);
    let custom = PlatformWaTemplate::template_for(event.key()).await?;
    let input = CustomerNoticeInput {
        event,
        shop_name: &shop.name,
        shop_slug: &shop.slug,
        customer_name: &customer.name,
        order_code: &order.code,
        track_token: &order.track_token,
        items_summary: &items_summary,
        total: order.total,
        pay_status: order.pay_status,
        est_ready_date: order.est_ready_date,
        include_stop_footer: true,
    };
    let mut body = build_official_notice_message(&input, custom.as_deref(), &shop.timezone);

    // Same condition that earns a stamp, so the line shows only on the notice that just added one.
    let earned_stamp =
        order.status == OrderStatus::Selesai && order.pay_status == PayStatus::Lunas && order.parent_order_id.is_none();
    if earned_stamp && let Some(card) = loyalty::customer_summary(shop.id, customer.id).await? {
        let main = body.strip_suffix(STOP_FOOTER).unwrap_or(&body).trim_end();
        body = format!(
            "{main}\nKartu stempel kamu: {}/{}. Lihat kartu dan hadiahnya di link di atas.\n{STOP_FOOTER}",
            card.stamps, card.target
        );
    }

    let msg = wa::enqueue(EnqueueWaInput {
        shop_id: Some(shop.id),
        order_id: Some(order.id),
        to_phone: customer.phone,
        body,
        kind: WaMessageKind::OrderNotice,
    })
    .await?;

    Ok(Some(msg))
}
