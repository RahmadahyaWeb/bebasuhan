mod support;

use app::actions::expenses::Period;
use app::actions::reports;
use app::models::{AuditLog, Branch, Expense, Order, PayStatus, Plan};
use app::support::format::{add_days, today_in};
use app::support::order_status::OrderStatus;
use app::support::tenant::ShopScope;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;
use support::{APP_HOST, order_with_pairs, shop_fixture};

async fn paid(order: &mut Order) -> laravel::Result<()> {
    let now: Timestamp = laravel::now().into();
    update!(order {
        pay_status: PayStatus::Lunas,
        paid_at: Some(now)
    })
    .await?;
    Ok(())
}

#[laravel::test]
async fn expenses_crud_follows_the_branch_switcher(app: Application) -> laravel::Result<()> {
    let fx = shop_fixture("exp-crud", "EXP", Plan::Pro).await?;
    let branch_b = create!(Branch {
        shop: &fx.shop,
        name: "Cabang Timur"
    })
    .await?;
    let today = today_in("Asia/Jakarta").to_string();
    let a = fx.branch.id.to_string();
    let b = branch_b.id.to_string();

    for (field, form) in [
        (
            "amount",
            vec![
                ("category", "gaji"),
                ("amount", "0"),
                ("expense_date", today.as_str()),
                ("branch_id", a.as_str()),
            ],
        ),
        (
            "category",
            vec![
                ("category", "jajan"),
                ("amount", "5000"),
                ("expense_date", today.as_str()),
                ("branch_id", a.as_str()),
            ],
        ),
        (
            "expense_date",
            vec![
                ("category", "gaji"),
                ("amount", "5000"),
                ("expense_date", "2999-01-01"),
                ("branch_id", a.as_str()),
            ],
        ),
    ] {
        app.post("/pengeluaran")
            .header("host", APP_HOST)
            .acting_as(&fx.owner)
            .form(form)
            .await
            .assert_invalid(&[field]);
    }
    app.post("/pengeluaran")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form([
            ("category", "sabun_bahan"),
            ("amount", "Rp 150.000"),
            ("expense_date", today.as_str()),
            ("branch_id", a.as_str()),
            ("note", "Sabun 5 liter"),
        ])
        .await
        .assert_redirect();
    app.post("/pengeluaran")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form([
            ("category", "sewa"),
            ("amount", "900000"),
            ("expense_date", today.as_str()),
            ("branch_id", b.as_str()),
        ])
        .await
        .assert_redirect();
    let rows = Expense::query().filter(Expense::shop_id.eq(fx.shop.id)).get().await?;
    assert_eq!(rows.len(), 2);
    let sabun = rows.iter().find(|e| e.branch_id == fx.branch.id).unwrap();
    assert_eq!(sabun.amount, 150_000);

    // All branches, then only B.
    app.get("/pengeluaran")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_ok()
        .assert_see("Rp1.050.000")
        .assert_see("Semua cabang");
    app.get("/pengeluaran")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .with_session(json!({ "active_branch_id": branch_b.id }))
        .await
        .assert_ok()
        .assert_see("Rp900.000")
        .assert_dont_see("Sabun 5 liter");

    app.post(format!("/pengeluaran/{}", sabun.id))
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form([
            ("category", "sabun_bahan"),
            ("amount", "175000"),
            ("expense_date", today.as_str()),
            ("branch_id", a.as_str()),
        ])
        .await
        .assert_redirect();
    assert_eq!(Expense::find_or_fail(sabun.id).await?.amount, 175_000);

    // Another tenant gets 404 and cannot use a foreign branch.
    let other = shop_fixture("exp-crud-b", "EXB", Plan::Pro).await?;
    app.post(format!("/pengeluaran/{}", sabun.id))
        .header("host", APP_HOST)
        .acting_as(&other.owner)
        .form([
            ("category", "gaji"),
            ("amount", "1"),
            ("expense_date", today.as_str()),
            ("branch_id", other.branch.id.to_string().as_str()),
        ])
        .await
        .assert_not_found();
    app.post(format!("/pengeluaran/{}/hapus", sabun.id))
        .header("host", APP_HOST)
        .acting_as(&other.owner)
        .await
        .assert_not_found();
    app.post("/pengeluaran")
        .header("host", APP_HOST)
        .acting_as(&other.owner)
        .form([
            ("category", "gaji"),
            ("amount", "1000"),
            ("expense_date", today.as_str()),
            ("branch_id", a.as_str()),
        ])
        .await
        .assert_invalid(&["branch_id"]);
    app.get("/pengeluaran")
        .header("host", APP_HOST)
        .acting_as(&other.owner)
        .await
        .assert_dont_see("Sabun 5 liter");

    app.post(format!("/pengeluaran/{}/hapus", sabun.id))
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_redirect_to("/pengeluaran");
    assert!(Expense::find(sabun.id).await?.is_none());
    for action in ["expense.create", "expense.update", "expense.delete"] {
        assert!(
            AuditLog::query()
                .filter(AuditLog::shop_id.eq(fx.shop.id) & AuditLog::action.eq(action))
                .first()
                .await?
                .is_some(),
            "{action}"
        );
    }

    let free = shop_fixture("exp-free", "EXF", Plan::Gratis).await?;
    app.get("/pengeluaran")
        .header("host", APP_HOST)
        .acting_as(&free.owner)
        .await
        .assert_ok()
        .assert_see("Pengeluaran &amp; laba bersih tersedia di paket Pro");
    app.post("/pengeluaran")
        .header("host", APP_HOST)
        .acting_as(&free.owner)
        .form([
            ("category", "gaji"),
            ("amount", "1000"),
            ("expense_date", today.as_str()),
        ])
        .await
        .assert_status(403);
    Ok(())
}

#[laravel::test]
async fn report_math_matches_fixtures_per_branch(app: Application) -> laravel::Result<()> {
    let fx = shop_fixture("rpt-math", "RPT", Plan::Pro).await?;
    let branch_b = create!(Branch {
        shop: &fx.shop,
        name: "Cabang Timur"
    })
    .await?;
    let (mut a1, _) = order_with_pairs(&fx, &fx.branch, "RPT-AAAAA1", OrderStatus::Selesai, 2).await?; // 100k paid
    paid(&mut a1).await?;
    let (_a2, _) = order_with_pairs(&fx, &fx.branch, "RPT-AAAAA2", OrderStatus::Dicuci, 1).await?; // 50k unpaid
    let (mut b1, _) = order_with_pairs(&fx, &branch_b, "RPT-AAAAA3", OrderStatus::Selesai, 3).await?; // 150k paid
    paid(&mut b1).await?;
    let (mut dead, _) = order_with_pairs(&fx, &branch_b, "RPT-AAAAA4", OrderStatus::Batal, 4).await?;
    paid(&mut dead).await?;
    let today = today_in("Asia/Jakarta");
    let t = today.to_string();
    for (branch, amount) in [(fx.branch.id, "30000"), (branch_b.id, "200000")] {
        app.post("/pengeluaran")
            .header("host", APP_HOST)
            .acting_as(&fx.owner)
            .form([
                ("category", "gaji"),
                ("amount", amount),
                ("expense_date", t.as_str()),
                ("branch_id", branch.to_string().as_str()),
            ])
            .await
            .assert_redirect();
    }

    let scope = ShopScope::for_user(&fx.owner, fx.shop.id).await?;
    let all = reports::report(
        &scope,
        Period {
            from: today,
            to: add_days(today, 1),
            branch_id: None,
        },
    )
    .await?;
    assert_eq!(
        (all.revenue, all.orders, all.pairs, all.expenses, all.net_profit),
        (250_000, 3, 6, 230_000, 20_000)
    );
    assert_eq!((all.unpaid.len(), all.unpaid_total), (1, 50_000));
    assert_eq!(all.top_services[0].pairs, 6);
    let b = all.per_branch.iter().find(|r| r.id == branch_b.id).unwrap();
    assert_eq!(
        (b.revenue, b.orders, b.expenses, b.profit),
        (150_000, 1, 200_000, -50_000)
    );
    let only_a = reports::report(
        &scope,
        Period {
            from: today,
            to: add_days(today, 1),
            branch_id: Some(fx.branch.id),
        },
    )
    .await?;
    assert_eq!(
        (only_a.revenue, only_a.expenses, only_a.net_profit),
        (100_000, 30_000, 70_000)
    );

    // Page follows the switcher: branch A never shows branch B's order.
    app.get("/laporan")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .with_session(json!({ "active_branch_id": fx.branch.id }))
        .await
        .assert_ok()
        .assert_see("Rp70.000")
        .assert_see("Cabang Pusat")
        .assert_see("RPT-AAAAA2")
        .assert_dont_see("RPT-AAAAA3");
    app.get("/laporan")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_ok()
        .assert_see("Rp250.000")
        .assert_see("Per cabang");

    // xlsx export: valid zip bytes, right headers.
    for kind in ["orders", "customers", "expenses"] {
        let res = app
            .get(format!("/laporan/ekspor?type={kind}&from={t}&to={t}"))
            .header("host", APP_HOST)
            .acting_as(&fx.owner)
            .await;
        res.assert_ok()
            .assert_header(
                "content-type",
                "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            )
            .assert_header_contains("content-disposition", &format!("bebasuhan-{kind}-"));
        assert!(res.text().starts_with("PK\u{3}\u{4}"), "{kind} is a zip");
    }
    app.get("/laporan/ekspor?type=gaji")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_status(400);

    // Free plan: today's summary only, no export.
    let free = shop_fixture("rpt-free", "RPF", Plan::Gratis).await?;
    let (mut f1, _) = order_with_pairs(&free, &free.branch, "RPF-AAAAA1", OrderStatus::Selesai, 1).await?;
    paid(&mut f1).await?;
    app.get("/laporan")
        .header("host", APP_HOST)
        .acting_as(&free.owner)
        .await
        .assert_ok()
        .assert_see("Omzet lunas hari ini")
        .assert_see("Rp50.000")
        .assert_dont_see("Layanan terlaris");
    app.get(format!("/laporan/ekspor?type=orders&from={t}&to={t}"))
        .header("host", APP_HOST)
        .acting_as(&free.owner)
        .await
        .assert_status(403);
    app.get("/laporan")
        .header("host", APP_HOST)
        .acting_as(&free.owner)
        .await
        .assert_dont_see("RPT-AAAAA2");
    Ok(())
}

#[laravel::test]
async fn staff_gets_redirected_on_owner_pages_and_403_on_actions(app: Application) -> laravel::Result<()> {
    let fx = shop_fixture("p6-staff", "PSS", Plan::Pro).await?;
    for path in [
        "/laporan",
        "/pengeluaran",
        "/modal",
        "/langganan",
        "/voucher",
        "/loyalti",
        "/ulasan",
    ] {
        app.get(path)
            .header("host", APP_HOST)
            .acting_as(&fx.staff)
            .await
            .assert_redirect_to("/");
    }
    for path in ["/laporan/ekspor?type=orders", "/ulasan/qr?format=png"] {
        app.get(path)
            .header("host", APP_HOST)
            .acting_as(&fx.staff)
            .await
            .assert_status(403);
    }
    for path in [
        "/pengeluaran",
        "/pengeluaran/1",
        "/pengeluaran/1/hapus",
        "/modal",
        "/modal/1",
        "/modal/1/hapus",
        "/voucher",
        "/voucher/1/aktif",
        "/voucher/1/hapus",
        "/kampanye",
        "/kampanye/otomatis",
        "/loyalti",
        "/loyalti/pratinjau",
        "/ulasan/1/tampil",
        "/pelanggan/1/hapus",
    ] {
        app.post(path)
            .header("host", APP_HOST)
            .acting_as(&fx.staff)
            .await
            .assert_status(403);
    }
    for path in ["/pelanggan", "/kampanye"] {
        app.get(path)
            .header("host", APP_HOST)
            .acting_as(&fx.staff)
            .await
            .assert_ok();
    }
    app.get("/langganan")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_ok()
        .assert_see("Paket sekarang");
    // Staff never sees finance links in the nav.
    app.get("/kampanye")
        .header("host", APP_HOST)
        .acting_as(&fx.staff)
        .await
        .assert_dont_see("href=\"/laporan\"")
        .assert_dont_see("href=\"/voucher\"");
    app.get("/kampanye")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_see("href=\"/laporan\"")
        .assert_see("Paket &amp; tagihan");
    Ok(())
}

#[laravel::test]
async fn revenue_counts_the_paid_day_and_counts_use_the_order_day(_app: Application) -> laravel::Result<()> {
    let fx = shop_fixture("rpt-paid-day", "RPD", Plan::Pro).await?;
    let now: Timestamp = laravel::now().into();
    let (mut old, _) = order_with_pairs(&fx, &fx.branch, "RPD-AAAAA1", OrderStatus::Selesai, 2).await?;
    update!(old {
        created_at: Timestamp::from_second(now.as_second() - 40 * 86_400).unwrap()
    })
    .await?;
    paid(&mut old).await?;
    let scope = ShopScope::for_user(&fx.owner, fx.shop.id).await?;
    let today = today_in("Asia/Jakarta");
    let r = reports::report(
        &scope,
        Period {
            from: today,
            to: add_days(today, 1),
            branch_id: None,
        },
    )
    .await?;
    assert_eq!((r.revenue, r.orders, r.pairs), (100_000, 0, 0));
    let back = add_days(today, -40);
    let r = reports::report(
        &scope,
        Period {
            from: back,
            to: add_days(back, 1),
            branch_id: None,
        },
    )
    .await?;
    assert_eq!((r.revenue, r.orders, r.pairs), (0, 1, 2));
    Ok(())
}
