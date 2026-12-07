mod support;

use app::jobs::PickupRemindersJob;
use app::models::{Customer, Order, Plan, PlatformWaTemplate, WaMessage, WaMessageKind, WaOptin, WaOptinStatus};
use app::support::order_status::OrderStatus;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use support::{order_with_pairs, shop_fixture, shop_host};

async fn reminders_for(order_id: u64) -> laravel::Result<u64> {
    WaMessage::query()
        .filter(WaMessage::order_id.eq(order_id) & WaMessage::kind.eq(WaMessageKind::OrderNotice))
        .count()
        .await
}

#[laravel::test]
async fn reminders_cap_at_two_and_storage_fee_accrues_daily(app: Application) -> laravel::Result<()> {
    let mut fx = shop_fixture("reminder-pro", "RMP", Plan::Pro).await?;
    update!(fx.shop {
        pickup_reminder_days: Some(2),
        storage_fee_start_days: Some(3),
        storage_fee_per_day: 5_000,
    })
    .await?;
    let now: Timestamp = laravel::now().into();
    let (mut opted, _) = order_with_pairs(&fx, &fx.branch, "RMP-AAAAA1", OrderStatus::SiapDiambil, 2).await?;
    update!(opted { ready_at: Some(now) }).await?;
    let customer = Customer::find_or_fail(opted.customer_id).await?;
    create!(WaOptin {
        shop: &fx.shop,
        phone: &customer.phone,
        status: WaOptinStatus::Aktif,
        source_order_id: Some(opted.id),
        updated_at: laravel::now(),
    })
    .await?;
    let (mut silent, _) = order_with_pairs(&fx, &fx.branch, "RMP-AAAAA2", OrderStatus::SiapDiambil, 1).await?;
    update!(silent { ready_at: Some(now) }).await?;

    let run = |days: i64| {
        app.travel(days.days());
        app.job(PickupRemindersJob)
    };

    run(1).await.assert_succeeded();
    assert_eq!(reminders_for(opted.id).await?, 0);

    run(1).await.assert_succeeded(); // day 2: first reminder
    assert_eq!(reminders_for(opted.id).await?, 1);
    let first = WaMessage::query()
        .filter(WaMessage::order_id.eq(opted.id))
        .first_or_fail()
        .await?;
    assert!(first.body.contains("pengingat ambil ke-1"));
    assert!(first.body.ends_with("Balas STOP untuk berhenti."));

    run(1).await.assert_succeeded(); // day 3: fee starts, no reminder
    let o = Order::find_or_fail(opted.id).await?;
    assert_eq!((o.storage_fee, o.total, o.pickup_reminders_sent), (5_000, 105_000, 1));
    assert_eq!(reminders_for(opted.id).await?, 1);

    run(1).await.assert_succeeded(); // day 4: second reminder
    assert_eq!(reminders_for(opted.id).await?, 2);

    run(6).await.assert_succeeded(); // day 10: capped, fee keeps growing
    run(0).await.assert_succeeded();
    let o = Order::find_or_fail(opted.id).await?;
    assert_eq!((o.storage_fee, o.total, o.pickup_reminders_sent), (40_000, 140_000, 2));
    assert_eq!(reminders_for(opted.id).await?, 2);

    // Not opted in: counter moves, no WA is queued.
    let s = Order::find_or_fail(silent.id).await?;
    assert_eq!(s.pickup_reminders_sent, 2);
    assert_eq!(reminders_for(silent.id).await?, 0);

    // Bill everywhere reads the server total.
    app.get(format!("/t/{}", o.track_token))
        .header("host", shop_host(&fx.shop))
        .await
        .assert_ok()
        .assert_see("Biaya simpan")
        .assert_see("Rp40.000")
        .assert_see("Rp140.000");
    app.get(format!("/t/{}/nota", o.track_token))
        .header("host", shop_host(&fx.shop))
        .await
        .assert_ok()
        .assert_see("Biaya simpan");
    Ok(())
}

#[laravel::test]
async fn free_shops_get_no_reminders_or_fees(app: Application) -> laravel::Result<()> {
    let mut fx = shop_fixture("reminder-free", "RMF", Plan::Gratis).await?;
    update!(fx.shop { pickup_reminder_days: Some(1), storage_fee_start_days: Some(1), storage_fee_per_day: 5_000 })
        .await?;
    let (mut order, _) = order_with_pairs(&fx, &fx.branch, "RMF-AAAAA1", OrderStatus::SiapDiambil, 1).await?;
    update!(order {
        ready_at: Some(Timestamp::from(laravel::now()))
    })
    .await?;

    app.travel(5.days());
    app.job(PickupRemindersJob).await.assert_succeeded();
    let o = Order::find_or_fail(order.id).await?;
    assert_eq!((o.storage_fee, o.pickup_reminders_sent), (0, 0));
    Ok(())
}

#[laravel::test]
async fn official_pickup_reminder_template_fills_reminder_variables(app: Application) -> laravel::Result<()> {
    let mut fx = shop_fixture("reminder-tpl", "RMT", Plan::Pro).await?;
    update!(fx.shop { pickup_reminder_days: Some(2) }).await?;
    let (mut order, _) = order_with_pairs(&fx, &fx.branch, "RMT-AAAAA1", OrderStatus::SiapDiambil, 1).await?;
    update!(order {
        ready_at: Some(laravel::now())
    })
    .await?;
    let customer = Customer::find_or_fail(order.customer_id).await?;
    create!(WaOptin {
        shop: &fx.shop,
        phone: &customer.phone,
        status: WaOptinStatus::Aktif,
        source_order_id: Some(order.id),
        updated_at: laravel::now(),
    })
    .await?;
    create!(PlatformWaTemplate {
        event: "pickup_reminder",
        template: Some(
            "Kak {nama}, {kode} sudah {hari_siap} hari siap (ke-{pengingat_ke}), tagihan {total}.".to_owned()
        ),
        created_at: laravel::now(),
        updated_at: laravel::now(),
    })
    .await?;

    app.travel(2.days());
    app.job(PickupRemindersJob).await.assert_succeeded();
    let msg = WaMessage::query()
        .filter(WaMessage::order_id.eq(order.id))
        .first_or_fail()
        .await?;
    assert_eq!(
        msg.body,
        "Kak Rina, RMT-AAAAA1 sudah 2 hari siap (ke-1), tagihan Rp50.000.\nBalas STOP untuk berhenti."
    );
    Ok(())
}
