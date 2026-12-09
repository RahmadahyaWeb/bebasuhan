mod support;

use app::actions::expenses::Period;
use app::actions::reports;
use app::models::{AuditLog, Branch, CapitalEntry, Order, PayStatus, Plan};
use app::support::format::{add_days, shop_day_start, today_in};
use app::support::order_status::OrderStatus;
use app::support::tenant::ShopScope;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::civil::Date;
use serde_json::json;
use support::{APP_HOST, order_with_pairs, shop_fixture};

const TZ: &str = "Asia/Jakarta";

async fn paid_on(order: &mut Order, day: Date) -> laravel::Result<()> {
    update!(order {
        pay_status: PayStatus::Lunas,
        paid_at: Some(shop_day_start(day, TZ))
    })
    .await?;
    Ok(())
}

#[laravel::test]
async fn capital_sets_the_cash_balance(app: Application) -> laravel::Result<()> {
    let fx = shop_fixture("cap-flow", "CAP", Plan::Pro).await?;
    let branch_b = create!(Branch {
        shop: &fx.shop,
        name: "Cabang Timur"
    })
    .await?;
    let today = today_in(TZ);
    let t = today.to_string();
    let a = fx.branch.id.to_string();
    let start = add_days(today, -5).to_string();

    for (field, amount, date) in [("amount", "0", t.as_str()), ("entry_date", "1000", "2999-01-01")] {
        app.post("/modal")
            .header("host", APP_HOST)
            .acting_as(&fx.owner)
            .form([("amount", amount), ("entry_date", date), ("branch_id", a.as_str())])
            .await
            .assert_invalid(&[field]);
    }

    // Paid before the opening balance: already part of the counted cash, so not added again.
    let (mut old, _) = order_with_pairs(&fx, &fx.branch, "CAP-AAAAA1", OrderStatus::Selesai, 2).await?;
    paid_on(&mut old, add_days(today, -10)).await?;
    let (mut fresh, _) = order_with_pairs(&fx, &fx.branch, "CAP-AAAAA2", OrderStatus::Selesai, 3).await?;
    paid_on(&mut fresh, today).await?;
    // Recorded before the capital but dated the same day: still listed after the opening balance.
    app.post("/pengeluaran")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form([
            ("category", "listrik"),
            ("amount", "10000"),
            ("expense_date", start.as_str()),
            ("branch_id", a.as_str()),
        ])
        .await
        .assert_redirect();
    app.post("/modal")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form([
            ("amount", "Rp 1.000.000"),
            ("entry_date", start.as_str()),
            ("branch_id", a.as_str()),
            ("note", "Uang laci"),
        ])
        .await
        .assert_redirect_to("/modal");
    app.post("/pengeluaran")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form([
            ("category", "gaji"),
            ("amount", "200000"),
            ("expense_date", t.as_str()),
            ("branch_id", a.as_str()),
        ])
        .await
        .assert_redirect();

    let scope = ShopScope::for_user(&fx.owner, fx.shop.id).await?;
    let only_a = Period {
        from: today,
        to: add_days(today, 1),
        branch_id: Some(fx.branch.id),
    };
    let flow = reports::cash_flow(&scope, only_a).await?;
    assert_eq!(
        (flow.opening, flow.capital, flow.revenue, flow.expenses, flow.closing()),
        (990_000, 0, 150_000, 200_000, 940_000)
    );

    // A period that starts before the opening balance counts from the opening date.
    let wide = reports::cash_flow(
        &scope,
        Period {
            from: add_days(today, -20),
            to: add_days(today, 1),
            branch_id: None,
        },
    )
    .await?;
    assert_eq!(
        (wide.opening, wide.capital, wide.revenue, wide.closing()),
        (0, 1_000_000, 150_000, 940_000)
    );
    assert_eq!(wide.since, Some(add_days(today, -5)));
    // Kartu mutasi: oldest first, the pre-capital order left out, running balance ends at the closing.
    let rows: Vec<(&str, i64, i64)> = wide
        .mutations
        .iter()
        .map(|m| (m.label.as_str(), m.amount, m.balance))
        .collect();
    assert_eq!(
        rows,
        vec![
            ("Modal awal", 1_000_000, 1_000_000),
            ("Listrik", -10_000, 990_000),
            ("Order CAP-AAAAA2", 150_000, 1_140_000),
            ("Gaji", -200_000, 940_000),
        ]
    );
    assert_eq!(wide.untracked, vec![branch_b.name.clone()]);

    app.get("/modal")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .with_session(json!({ "active_branch_id": fx.branch.id }))
        .await
        .assert_ok()
        .assert_see("Rp940.000")
        .assert_see("Modal awal")
        .assert_see("Uang laci");
    app.get("/laporan")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .with_session(json!({ "active_branch_id": fx.branch.id }))
        .await
        .assert_ok()
        .assert_see("Arus kas")
        .assert_see("Rp940.000")
        .assert_see("Kartu mutasi")
        .assert_see("Order CAP-AAAAA2")
        .assert_dont_see("Order CAP-AAAAA1");
    // Branch B has no capital yet: honest empty state.
    app.get("/laporan")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .with_session(json!({ "active_branch_id": branch_b.id }))
        .await
        .assert_ok()
        .assert_see("Catat modal awal");

    // A month before the first capital is not a zero balance, it is not tracked yet.
    let before = add_days(add_days(today, -5).first_of_month(), -1).to_string();
    app.get(format!("/laporan?bulan={}", &before[..7]))
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .with_session(json!({ "active_branch_id": fx.branch.id }))
        .await
        .assert_ok()
        .assert_see("sesudah periode ini")
        .assert_dont_see("Saldo akhir");

    let entry = CapitalEntry::query()
        .filter(CapitalEntry::shop_id.eq(fx.shop.id))
        .first_or_fail()
        .await?;
    assert_eq!(entry.amount, 1_000_000);
    app.post(format!("/modal/{}", entry.id))
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form([
            ("amount", "1500000"),
            ("entry_date", start.as_str()),
            ("branch_id", a.as_str()),
        ])
        .await
        .assert_redirect_to("/modal");
    assert_eq!(reports::cash_flow(&scope, only_a).await?.closing(), 1_440_000);

    // Another tenant gets 404 and cannot use a foreign branch.
    let other = shop_fixture("cap-flow-b", "CAQ", Plan::Pro).await?;
    let other_branch = other.branch.id.to_string();
    app.post(format!("/modal/{}", entry.id))
        .header("host", APP_HOST)
        .acting_as(&other.owner)
        .form([
            ("amount", "1"),
            ("entry_date", t.as_str()),
            ("branch_id", other_branch.as_str()),
        ])
        .await
        .assert_not_found();
    app.post(format!("/modal/{}/hapus", entry.id))
        .header("host", APP_HOST)
        .acting_as(&other.owner)
        .await
        .assert_not_found();
    app.post("/modal")
        .header("host", APP_HOST)
        .acting_as(&other.owner)
        .form([
            ("amount", "1000"),
            ("entry_date", t.as_str()),
            ("branch_id", a.as_str()),
        ])
        .await
        .assert_invalid(&["branch_id"]);
    app.get("/modal")
        .header("host", APP_HOST)
        .acting_as(&other.owner)
        .await
        .assert_ok()
        .assert_dont_see("Uang laci");

    app.post(format!("/modal/{}/hapus", entry.id))
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_redirect_to("/modal");
    assert!(CapitalEntry::find(entry.id).await?.is_none());
    assert!(reports::cash_flow(&scope, only_a).await?.since.is_none());
    for action in ["capital.create", "capital.update", "capital.delete"] {
        assert!(
            AuditLog::query()
                .filter(AuditLog::shop_id.eq(fx.shop.id) & AuditLog::action.eq(action))
                .first()
                .await?
                .is_some(),
            "{action}"
        );
    }

    let free = shop_fixture("cap-free", "CAF", Plan::Gratis).await?;
    app.get("/modal")
        .header("host", APP_HOST)
        .acting_as(&free.owner)
        .await
        .assert_ok()
        .assert_see("Modal &amp; saldo kas tersedia di paket Pro");
    app.post("/modal")
        .header("host", APP_HOST)
        .acting_as(&free.owner)
        .form([("amount", "1000"), ("entry_date", t.as_str())])
        .await
        .assert_status(403);
    Ok(())
}
