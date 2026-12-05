mod support;

use app::actions::campaigns::run_auto_campaigns;
use app::models::{Campaign, CampaignQueueEntry, Customer, Plan, QueueStatus};
use app::support::order_status::OrderStatus;
use laravel::model::update;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use support::{APP_HOST, order_with_pairs, shop_fixture};

#[laravel::test]
async fn manual_campaign_skips_opted_out_customers_and_tracks_sends(app: Application) -> laravel::Result<()> {
    let fx = shop_fixture("cmp-manual", "CMM", Plan::Pro).await?;
    let (a, _) = order_with_pairs(&fx, &fx.branch, "CMM-AAAAA1", OrderStatus::Selesai, 1).await?;
    let (b, _) = order_with_pairs(&fx, &fx.branch, "CMM-AAAAA2", OrderStatus::Selesai, 1).await?;
    let (c, _) = order_with_pairs(&fx, &fx.branch, "CMM-AAAAA3", OrderStatus::Selesai, 1).await?;
    let mut opted_out = Customer::find_or_fail(c.customer_id).await?;
    update!(opted_out { promo_opt_out: true }).await?;

    app.post("/kampanye")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form([
            ("name", "Promo"),
            ("template", "Halo {nama}, mampir ke {link_toko} ya {voucher}"),
        ])
        .await
        .assert_invalid(&["voucher_id"]);
    app.post("/kampanye")
        .header("host", APP_HOST)
        .acting_as(&fx.staff)
        .form([("name", "Promo"), ("template", "Halo {nama}")])
        .await
        .assert_status(403);
    app.post("/kampanye")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form([
            ("name", "Promo Desember"),
            ("template", "Halo {nama}, mampir ke {link_toko} ya"),
        ])
        .await
        .assert_redirect();
    let campaign = Campaign::query()
        .filter(Campaign::shop_id.eq(fx.shop.id))
        .first_or_fail()
        .await?;
    let queue = CampaignQueueEntry::query()
        .filter(CampaignQueueEntry::campaign_id.eq(campaign.id))
        .get()
        .await?;
    assert_eq!(queue.len(), 2, "opted-out customer is not queued");
    assert!(queue.iter().all(|q| q.customer_id != c.customer_id));
    assert!(queue[0].message.starts_with("Halo Rina, mampir ke http"));

    // Opting out after the queue was built hides the entry and blocks sending.
    let entry_b = queue.iter().find(|q| q.customer_id == b.customer_id).unwrap();
    let mut late = Customer::find_or_fail(b.customer_id).await?;
    update!(late { promo_opt_out: true }).await?;
    app.post(format!("/kampanye/antrian/{}", entry_b.id))
        .header("host", APP_HOST)
        .acting_as(&fx.staff)
        .form([("action", "kirim")])
        .await
        .assert_redirect_to(format!("/kampanye/{}", campaign.id));
    assert_eq!(
        CampaignQueueEntry::find_or_fail(entry_b.id).await?.status,
        QueueStatus::Menunggu
    );

    // Staff sends the rest through wa.me; it is tracked.
    let entry_a = queue.iter().find(|q| q.customer_id == a.customer_id).unwrap();
    let page = app
        .get(format!("/kampanye/{}", campaign.id))
        .header("host", APP_HOST)
        .acting_as(&fx.staff)
        .await;
    page.assert_ok();
    let res = app
        .post(format!("/kampanye/antrian/{}", entry_a.id))
        .header("host", APP_HOST)
        .acting_as(&fx.staff)
        .form([("action", "kirim")])
        .await;
    res.assert_redirect();
    res.assert_header_contains("location", "https://wa.me/62");
    let sent = CampaignQueueEntry::find_or_fail(entry_a.id).await?;
    assert_eq!(sent.status, QueueStatus::Terkirim);
    assert_eq!(sent.sent_by, Some(fx.staff.id));

    // "Stop promo" from the queue flips the customer's flag.
    let mut back_in = Customer::find_or_fail(b.customer_id).await?;
    update!(back_in { promo_opt_out: false }).await?;
    app.post(format!("/kampanye/antrian/{}", entry_b.id))
        .header("host", APP_HOST)
        .acting_as(&fx.staff)
        .form([("action", "stop-promo")])
        .await
        .assert_redirect();
    assert!(Customer::find_or_fail(b.customer_id).await?.promo_opt_out);

    // Other tenants get 404.
    let other = shop_fixture("cmp-manual-b", "CMB", Plan::Pro).await?;
    app.get(format!("/kampanye/{}", campaign.id))
        .header("host", APP_HOST)
        .acting_as(&other.owner)
        .await
        .assert_not_found();
    app.post(format!("/kampanye/antrian/{}", entry_a.id))
        .header("host", APP_HOST)
        .acting_as(&other.staff)
        .form([("action", "lewati")])
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn wash_reminder_auto_campaign_runs_on_schedule_once(app: Application) -> laravel::Result<()> {
    let fx = shop_fixture("cmp-auto", "CMA", Plan::Pro).await?;
    let (mut order, _) = order_with_pairs(&fx, &fx.branch, "CMA-AAAAA1", OrderStatus::Selesai, 1).await?;
    let now: Timestamp = laravel::now().into();
    update!(order {
        completed_at: Some(now)
    })
    .await?;
    let (other, _) = order_with_pairs(&fx, &fx.branch, "CMA-AAAAA2", OrderStatus::Selesai, 1).await?;
    let mut opted_out = Customer::find_or_fail(other.customer_id).await?;
    update!(opted_out { promo_opt_out: true }).await?;

    app.post("/kampanye/otomatis")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form([
            ("kind", "cuci_ulang"),
            ("active", "on"),
            ("trigger_days", "3"),
            ("template", "Halo {nama}, waktunya cuci lagi. {link_toko}"),
        ])
        .await
        .assert_redirect_to("/kampanye#otomatis")
        .assert_session_has("error", serde_json::json!("Isi jumlah hari 7 sampai 365."));
    app.post("/kampanye/otomatis")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form([
            ("kind", "cuci_ulang"),
            ("active", "on"),
            ("trigger_days", "7"),
            ("template", "Halo {nama}, waktunya cuci lagi. {link_toko}"),
        ])
        .await
        .assert_redirect_to("/kampanye#otomatis");

    assert_eq!(run_auto_campaigns().await?, 0, "too early");
    app.travel(7.days());
    assert_eq!(run_auto_campaigns().await?, 1);
    assert_eq!(run_auto_campaigns().await?, 0, "dedupe keeps one reminder per order");
    let queued = CampaignQueueEntry::query()
        .filter(CampaignQueueEntry::shop_id.eq(fx.shop.id))
        .get()
        .await?;
    assert_eq!(queued.len(), 1);
    assert_eq!(queued[0].customer_id, order.customer_id);
    // Past the 7-day catch-up window nothing new is added.
    app.travel(10.days());
    assert_eq!(run_auto_campaigns().await?, 0);
    Ok(())
}

#[laravel::test]
async fn birthday_campaign_and_free_shops(app: Application) -> laravel::Result<()> {
    let fx = shop_fixture("cmp-bday", "CMY", Plan::Pro).await?;
    let (order, _) = order_with_pairs(&fx, &fx.branch, "CMY-AAAAA1", OrderStatus::Selesai, 1).await?;
    let tomorrow = app::support::format::add_days(app::support::format::today_in("Asia/Jakarta"), 1);
    let mut customer = Customer::find_or_fail(order.customer_id).await?;
    let birth: laravel::time::civil::Date = format!("1990-{:02}-{:02}", tomorrow.month(), tomorrow.day())
        .parse()
        .unwrap();
    update!(customer {
        birth_date: Some(birth)
    })
    .await?;
    app.post("/kampanye/otomatis")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form([
            ("kind", "ulang_tahun"),
            ("active", "on"),
            ("template", "Selamat ulang tahun, {nama}!"),
        ])
        .await
        .assert_redirect_to("/kampanye#otomatis");
    assert_eq!(run_auto_campaigns().await?, 0);
    app.travel(1.days());
    assert_eq!(run_auto_campaigns().await?, 1);
    assert_eq!(run_auto_campaigns().await?, 0);

    let free = shop_fixture("cmp-free", "CMF", Plan::Gratis).await?;
    app.get("/kampanye")
        .header("host", APP_HOST)
        .acting_as(&free.owner)
        .await
        .assert_ok()
        .assert_see("Lihat paket Pro");
    Ok(())
}

#[laravel::test]
async fn win_back_campaign_queues_sleeping_customers_once(app: Application) -> laravel::Result<()> {
    let fx = shop_fixture("cmp-winback", "CMW", Plan::Pro).await?;
    let (order, _) = order_with_pairs(&fx, &fx.branch, "CMW-AAAAA1", OrderStatus::Selesai, 1).await?;
    app.post("/kampanye/otomatis")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form([
            ("kind", "ajakan_balik"),
            ("active", "on"),
            ("template", "Halo {nama}, lama nggak mampir. {link_toko}"),
        ])
        .await
        .assert_redirect_to("/kampanye#otomatis");
    assert_eq!(run_auto_campaigns().await?, 0, "still active");
    app.travel(61.days());
    assert_eq!(run_auto_campaigns().await?, 1);
    assert_eq!(run_auto_campaigns().await?, 0, "one win-back per last order");
    let queued = CampaignQueueEntry::query()
        .filter(CampaignQueueEntry::shop_id.eq(fx.shop.id))
        .get()
        .await?;
    assert_eq!(queued[0].customer_id, order.customer_id);
    Ok(())
}
