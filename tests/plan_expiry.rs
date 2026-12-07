mod support;

use app::actions::plan_expiry::{PlanExpiryRun, run_plan_expiry};
use app::actions::quota;
use app::jobs::ExpireProJob;
use app::models::{AuditLog, Order, Plan, Shop, WaMessage, WaMessageKind};
use app::support::order_status::OrderStatus;
use laravel::model::update;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use support::{APP_HOST, ShopFixture, order_with_pairs, shop_fixture, shop_host};

const END: &str = "2026-12-29T05:00:00Z";

fn end() -> Timestamp {
    END.parse().unwrap()
}

async fn pro_shop(slug: &str, prefix: &str) -> laravel::Result<ShopFixture> {
    let mut fx = shop_fixture(slug, prefix, Plan::Pro).await?;
    update!(fx.shop {
        pro_until: Some(end()),
        owner_wa_phone: Some("6281233334444".to_owned()),
    })
    .await?;
    Ok(fx)
}

async fn notices(fx: &ShopFixture) -> laravel::Result<Vec<String>> {
    Ok(WaMessage::query()
        .filter(WaMessage::shop_id.eq(fx.shop.id) & WaMessage::kind.eq(WaMessageKind::OwnerNotice))
        .order_by(WaMessage::id.asc())
        .get()
        .await?
        .into_iter()
        .map(|m| m.body)
        .collect())
}

async fn shop(fx: &ShopFixture) -> laravel::Result<Shop> {
    Ok(Shop::find(fx.shop.id).await?.expect("shop exists"))
}

fn run(downgraded: u64, notices: u64) -> PlanExpiryRun {
    PlanExpiryRun { downgraded, notices }
}

#[laravel::test]
async fn seven_day_notice_is_sent_once(app: Application) -> laravel::Result<()> {
    let fx = pro_shop("pro-h7", "PH7").await?;

    app.travel_to(end() - (24 * 8).hours());
    assert_eq!(run_plan_expiry().await?, run(0, 0));
    app.travel_to(end() - (24 * 7).hours() + 1.minutes());
    assert_eq!(run_plan_expiry().await?, run(0, 1));
    app.job(ExpireProJob).await.assert_succeeded();
    app.travel_to(end() - (24 * 6).hours());
    assert_eq!(run_plan_expiry().await?, run(0, 0));

    let sent = notices(&fx).await?;
    assert_eq!(
        sent,
        ["Pengingat: masa aktif Pro untuk Fase Lima Clean berakhir 7 hari lagi (29 Des 2026)."]
    );
    assert!(shop(&fx).await?.is_pro());
    Ok(())
}

#[laravel::test]
async fn one_day_notice_follows_and_is_not_repeated(app: Application) -> laravel::Result<()> {
    let fx = pro_shop("pro-h1", "PH1").await?;

    app.travel_to(end() - (24 * 6).hours());
    run_plan_expiry().await?;
    app.travel_to(end() - 24.hours() + 1.minutes());
    assert_eq!(run_plan_expiry().await?, run(0, 1));
    app.travel_to(end() - 1.minutes());
    assert_eq!(run_plan_expiry().await?, run(0, 0));

    let sent = notices(&fx).await?;
    assert_eq!(sent.len(), 2);
    assert_eq!(
        sent[1],
        "Pengingat: masa aktif Pro untuk Fase Lima Clean berakhir besok (29 Des 2026)."
    );
    Ok(())
}

#[laravel::test]
async fn a_late_first_run_sends_only_the_one_day_notice(app: Application) -> laravel::Result<()> {
    let fx = pro_shop("pro-telat", "PTL").await?;

    app.travel_to(end() - 12.hours());
    assert_eq!(run_plan_expiry().await?, run(0, 1));
    app.travel_to(end() - 6.hours());
    assert_eq!(run_plan_expiry().await?, run(0, 0));

    let sent = notices(&fx).await?;
    assert_eq!(sent.len(), 1);
    assert!(sent[0].contains("berakhir besok"));
    Ok(())
}

#[laravel::test]
async fn pro_drops_to_free_exactly_at_the_end_and_keeps_data(app: Application) -> laravel::Result<()> {
    let fx = pro_shop("pro-habis", "PHB").await?;
    order_with_pairs(&fx, &fx.branch, "PHB-001", OrderStatus::Diterima, 1).await?;
    let orders_before = Order::query().filter(Order::shop_id.eq(fx.shop.id)).count().await?;

    app.travel_to(end() - 1.seconds());
    assert_eq!(run_plan_expiry().await?.downgraded, 0);
    assert!(shop(&fx).await?.is_pro());

    app.travel_to(end());
    assert_eq!(run_plan_expiry().await?.downgraded, 1);
    let row = shop(&fx).await?;
    assert_eq!(row.plan, Plan::Gratis);
    assert_eq!(row.pro_until, Some(end()));
    assert_eq!(
        Order::query().filter(Order::shop_id.eq(fx.shop.id)).count().await?,
        orders_before
    );

    let log = AuditLog::query()
        .filter(AuditLog::shop_id.eq(fx.shop.id) & AuditLog::action.eq("plan.expired"))
        .first()
        .await?
        .expect("audit row");
    assert_eq!(log.actor_user_id, None);

    // The 30-order limit starts the month after Pro ended (29 Dec WIB → 1 Jan WIB).
    assert!(!quota::quota_applies(&row, "2026-12-31T16:59:00Z".parse()?));
    assert!(quota::quota_applies(&row, "2026-12-31T17:00:00Z".parse()?));

    // Pro features lock again: the storefront shows the made-with badge.
    app.get("/")
        .header("host", shop_host(&row))
        .await
        .assert_ok()
        .assert_see("Dibuat dengan");

    // Running again changes nothing.
    app.travel_to(end() + 24.hours());
    assert_eq!(run_plan_expiry().await?, run(0, 0));
    assert_eq!(
        AuditLog::query()
            .filter(AuditLog::shop_id.eq(fx.shop.id) & AuditLog::action.eq("plan.expired"))
            .count()
            .await?,
        1
    );

    // After renewing, the owner's /riwayat shows the downgrade.
    let mut row = row;
    update!(row {
        plan: Plan::Pro,
        pro_until: Some(end() + (24 * 30).hours())
    })
    .await?;
    app.get("/riwayat")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_ok()
        .assert_see("Masa Pro habis, toko kembali ke paket Gratis")
        .assert_see("Data tetap tersimpan. Perpanjang di Paket &amp; tagihan.")
        .assert_see("Sistem");
    Ok(())
}

#[laravel::test]
async fn renewed_before_the_end_neither_drops_nor_sends_stale_notices(app: Application) -> laravel::Result<()> {
    let mut fx = pro_shop("pro-perpanjang", "PPJ").await?;

    app.travel_to(end() - (24 * 6).hours());
    assert_eq!(run_plan_expiry().await?, run(0, 1));

    let new_end: Timestamp = "2027-01-29T05:00:00Z".parse()?;
    update!(fx.shop { pro_until: Some(new_end) }).await?;

    // Old dates pass: no 1-day notice for 29 Dec, no downgrade.
    app.travel_to(end() - 12.hours());
    assert_eq!(run_plan_expiry().await?, run(0, 0));
    app.travel_to(end() + 1.minutes());
    assert_eq!(run_plan_expiry().await?, run(0, 0));
    assert!(shop(&fx).await?.is_pro());

    // The new end date gets its own notices.
    app.travel_to(new_end - (24 * 6).hours());
    assert_eq!(run_plan_expiry().await?, run(0, 1));
    let sent = notices(&fx).await?;
    assert_eq!(sent.len(), 2);
    assert!(sent[1].contains("7 hari lagi (29 Jan 2027)"));
    Ok(())
}

#[laravel::test]
async fn running_the_job_twice_at_the_same_moment_does_not_double(app: Application) -> laravel::Result<()> {
    let near = pro_shop("pro-dobel-a", "PDA").await?;
    let gone = pro_shop("pro-dobel-b", "PDB").await?;
    let mut gone_shop = gone.shop.clone();
    update!(gone_shop {
        pro_until: Some(end() - (24 * 4).hours())
    })
    .await?;

    app.travel_to(end() - (24 * 3).hours());
    app.job(ExpireProJob).await.assert_succeeded();
    app.job(ExpireProJob).await.assert_succeeded();

    assert_eq!(notices(&near).await?.len(), 1);
    assert_eq!(shop(&gone).await?.plan, Plan::Gratis);
    assert_eq!(
        AuditLog::query()
            .filter(AuditLog::shop_id.eq(gone.shop.id) & AuditLog::action.eq("plan.expired"))
            .count()
            .await?,
        1
    );
    Ok(())
}
