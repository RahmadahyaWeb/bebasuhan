mod support;

use app::actions::customers::ANONYMIZED_NAME;
use app::actions::expenses::Period;
use app::actions::{orders, reports};
use app::models::{AuditLog, Customer, CustomerTag, PayStatus, Plan, Voucher, VoucherRedemption, VoucherType};
use app::support::format::{add_days, today_in};
use app::support::order_status::OrderStatus;
use app::support::tenant::ShopScope;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use support::{APP_HOST, order_with_pairs, shop_fixture};

#[laravel::test]
async fn anonymizing_a_customer_removes_pii_but_keeps_report_totals(app: Application) -> laravel::Result<()> {
    let fx = shop_fixture("crm-pdp", "PDP", Plan::Pro).await?;
    let (mut order, _) = order_with_pairs(&fx, &fx.branch, "PDP-AAAAA1", OrderStatus::Selesai, 2).await?;
    let now: Timestamp = laravel::now().into();
    update!(order {
        pay_status: PayStatus::Lunas,
        paid_at: Some(now)
    })
    .await?;
    let customer_id = order.customer_id;
    let scope = ShopScope::for_user(&fx.owner, fx.shop.id).await?;
    let today = today_in("Asia/Jakarta");
    let period = || Period {
        from: today,
        to: add_days(today, 1),
        branch_id: None,
    };
    let before = reports::report(&scope, period()).await?;
    assert_eq!(before.revenue, 100_000);

    // Staff may not delete personal data.
    app.post(format!("/pelanggan/{customer_id}/hapus"))
        .header("host", APP_HOST)
        .acting_as(&fx.staff)
        .await
        .assert_status(403);

    app.post(format!("/pelanggan/{customer_id}/hapus"))
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_redirect();

    let customer = Customer::find_or_fail(customer_id).await?;
    assert_eq!(customer.name, ANONYMIZED_NAME);
    assert!(customer.phone.starts_with("hapus-"));
    assert!(customer.anonymized_at.is_some());
    let after = reports::report(&scope, period()).await?;
    assert_eq!(
        (after.revenue, after.orders, after.pairs),
        (before.revenue, before.orders, before.pairs)
    );
    assert!(
        AuditLog::query()
            .filter(AuditLog::shop_id.eq(fx.shop.id) & AuditLog::action.eq("customer.anonymize"))
            .first()
            .await?
            .is_some()
    );
    app.get("/pelanggan")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_ok()
        .assert_see(ANONYMIZED_NAME)
        .assert_dont_see("Rina Pelanggan");
    Ok(())
}

#[laravel::test]
async fn tags_notes_and_segment_filters(app: Application) -> laravel::Result<()> {
    let fx = shop_fixture("crm-tags", "TAG", Plan::Pro).await?;
    let (order, _) = order_with_pairs(&fx, &fx.branch, "TAG-AAAAA1", OrderStatus::Selesai, 1).await?;
    let id = order.customer_id;

    // Staff can tag and note customers.
    app.post(format!("/pelanggan/{id}"))
        .header("host", APP_HOST)
        .acting_as(&fx.staff)
        .form([
            ("tags", "Sepatu Putih, VIP"),
            ("note", "Suka wangi lemon"),
            ("birth_date", "1995-12-05"),
        ])
        .await
        .assert_redirect_to(format!("/pelanggan/{id}"));
    let tags: Vec<String> = CustomerTag::query()
        .filter(CustomerTag::customer_id.eq(id))
        .get()
        .await?
        .into_iter()
        .map(|t| t.tag)
        .collect();
    assert_eq!(tags.len(), 2);
    assert!(tags.contains(&"sepatu putih".to_owned()));
    app.post(format!("/pelanggan/{id}"))
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form([("birth_date", "2026-13-40")])
        .await
        .assert_invalid(&["birth_date"]);

    app.get("/pelanggan?tag=sepatu%20putih")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_ok()
        .assert_see("Rina Pelanggan");
    // One order → baru, not langganan.
    app.get("/pelanggan?segmen=baru")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_see("Rina Pelanggan");
    app.get("/pelanggan?segmen=langganan")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_dont_see("Rina Pelanggan");
    Ok(())
}

#[laravel::test]
async fn customers_are_tenant_isolated(app: Application) -> laravel::Result<()> {
    let a = shop_fixture("crm-iso-a", "ISA", Plan::Pro).await?;
    let b = shop_fixture("crm-iso-b", "ISB", Plan::Pro).await?;
    let (order, _) = order_with_pairs(&a, &a.branch, "ISA-AAAAA1", OrderStatus::Selesai, 1).await?;
    let id = order.customer_id;
    app.get(format!("/pelanggan/{id}"))
        .header("host", APP_HOST)
        .acting_as(&b.owner)
        .await
        .assert_not_found();
    app.post(format!("/pelanggan/{id}"))
        .header("host", APP_HOST)
        .acting_as(&b.staff)
        .form([("note", "x")])
        .await
        .assert_not_found();
    app.post(format!("/pelanggan/{id}/hapus"))
        .header("host", APP_HOST)
        .acting_as(&b.owner)
        .await
        .assert_not_found();
    app.post(format!("/pelanggan/{id}/stempel/hapus"))
        .header("host", APP_HOST)
        .acting_as(&b.owner)
        .await
        .assert_not_found();
    app.get("/pelanggan")
        .header("host", APP_HOST)
        .acting_as(&b.owner)
        .await
        .assert_dont_see("Rina Pelanggan");
    assert_eq!(Customer::find_or_fail(id).await?.name, "Rina Pelanggan");
    Ok(())
}

async fn voucher(shop: &app::models::Shop, code: &str) -> laravel::Result<Voucher> {
    create!(Voucher {
        shop: shop,
        code,
        kind: VoucherType::Nominal,
        value: 10_000,
        min_spend: 0,
        max_uses_per_customer: 1,
        active: true,
    })
    .await
}

#[laravel::test]
async fn vouchers_are_checked_on_the_server(app: Application) -> laravel::Result<()> {
    let fx = shop_fixture("crm-vch", "VCH", Plan::Pro).await?;
    let now: Timestamp = laravel::now().into();

    // Owner creates; bad input rejected with field errors.
    app.post("/voucher")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form([
            ("code", "hemat10"),
            ("kind", "persen"),
            ("value", "10"),
            ("max_uses_per_customer", "1"),
        ])
        .await
        .assert_redirect_to("/voucher");
    let created = Voucher::query()
        .filter(Voucher::shop_id.eq(fx.shop.id) & Voucher::code.eq("HEMAT10"))
        .first_or_fail()
        .await?;
    assert_eq!((created.kind, created.value), (VoucherType::Persen, 10));
    for (field, form) in [
        ("value", vec![("code", "PERSEN1"), ("kind", "persen"), ("value", "150")]),
        ("code", vec![("code", "x"), ("kind", "nominal"), ("value", "5000")]),
        (
            "expires_at",
            vec![
                ("code", "TGL1"),
                ("kind", "nominal"),
                ("value", "5000"),
                ("starts_at", "2026-12-10"),
                ("expires_at", "2026-12-01"),
            ],
        ),
    ] {
        app.post("/voucher")
            .header("host", APP_HOST)
            .acting_as(&fx.owner)
            .form(form)
            .await
            .assert_invalid(&[field]);
    }
    app.post("/voucher")
        .header("host", APP_HOST)
        .acting_as(&fx.staff)
        .form([("code", "STAFF1"), ("kind", "nominal"), ("value", "5000")])
        .await
        .assert_status(403);

    let mut expired = voucher(&fx.shop, "LEWAT1").await?;
    update!(expired { expires_at: Some(now) }).await?;
    let mut later = voucher(&fx.shop, "NANTI1").await?;
    update!(later {
        starts_at: Some(Timestamp::from_second(now.as_second() + 86_400).unwrap())
    })
    .await?;
    let mut off = voucher(&fx.shop, "MATI01").await?;
    update!(off { active: false }).await?;
    let mut min = voucher(&fx.shop, "MINIM1").await?;
    update!(min { min_spend: 200_000 }).await?;
    let mut vip = voucher(&fx.shop, "VIPONLY").await?;
    update!(vip {
        segment: Some("vip".to_owned())
    })
    .await?;
    let mut quota = voucher(&fx.shop, "KUOTA1").await?;
    update!(quota { max_uses: Some(1) }).await?;
    let (used, _) = order_with_pairs(&fx, &fx.branch, "VCH-AAAAA1", OrderStatus::Diterima, 1).await?;
    create!(VoucherRedemption {
        shop: &fx.shop,
        voucher: &quota,
        order: &used,
        customer_id: used.customer_id,
        discount: 10_000
    })
    .await?;

    let cases = [
        ("LEWAT1", "Voucher ini sudah kedaluwarsa."),
        ("NANTI1", "Voucher ini belum bisa dipakai."),
        ("MATI01", "Voucher ini sudah tidak aktif."),
        ("MINIM1", "Minimum belanja Rp200.000."),
        ("VIPONLY", "Voucher ini khusus untuk segmen pelanggan tertentu."),
        ("KUOTA1", "Kuota voucher ini sudah habis."),
        ("TIDAKADA", "Kode voucher tidak dikenal."),
    ];
    for (code, msg) in cases {
        let res = orders::preview_voucher(&fx.shop, code, 100_000, Some("6289900001111")).await?;
        assert_eq!(res.err().as_deref(), Some(msg), "{code}");
    }
    assert!(
        orders::preview_voucher(&fx.shop, "HEMAT10", 100_000, Some("6289900001111"))
            .await?
            .is_ok()
    );

    // Free shops never accept vouchers.
    let free = shop_fixture("crm-vch-free", "VCF", Plan::Gratis).await?;
    voucher(&free.shop, "GRATIS1").await?;
    assert!(
        orders::preview_voucher(&free.shop, "GRATIS1", 100_000, None)
            .await?
            .is_err()
    );

    // Another tenant cannot toggle or delete it.
    let other = shop_fixture("crm-vch-b", "VCB", Plan::Pro).await?;
    app.post(format!("/voucher/{}/hapus", created.id))
        .header("host", APP_HOST)
        .acting_as(&other.owner)
        .await
        .assert_not_found();
    app.post(format!("/voucher/{}/aktif", created.id))
        .header("host", APP_HOST)
        .acting_as(&other.owner)
        .await
        .assert_not_found();
    assert!(Voucher::find(created.id).await?.is_some());
    Ok(())
}

#[laravel::test]
async fn every_segment_rule_holds_against_real_orders(app: Application) -> laravel::Result<()> {
    let fx = shop_fixture("crm-seg", "SEG", Plan::Pro).await?;
    let now: Timestamp = laravel::now().into();
    let ago = |d: i64| Timestamp::from_second(now.as_second() - d * 86_400).unwrap();

    // Regular: 3 orders in the last 90 days, all paid → langganan + VIP (top spender).
    let (first, _) = order_with_pairs(&fx, &fx.branch, "SEG-AAAAA1", OrderStatus::Selesai, 4).await?;
    let regular = first.customer_id;
    for (code, days) in [("SEG-AAAAA1", 1), ("SEG-AAAAA2", 20), ("SEG-AAAAA3", 50)] {
        let mut o = if code == "SEG-AAAAA1" {
            first.clone()
        } else {
            order_with_pairs(&fx, &fx.branch, code, OrderStatus::Selesai, 4)
                .await?
                .0
        };
        update!(o {
            customer_id: regular,
            pay_status: PayStatus::Lunas,
            paid_at: Some(ago(days)),
            created_at: ago(days)
        })
        .await?;
    }
    // Newcomer: one order → baru.
    let (newcomer, _) = order_with_pairs(&fx, &fx.branch, "SEG-AAAAA4", OrderStatus::Diterima, 1).await?;
    // Sleeper: two orders, last one 61 days ago → tidur.
    let (mut s1, _) = order_with_pairs(&fx, &fx.branch, "SEG-AAAAA5", OrderStatus::Selesai, 1).await?;
    let sleeper = s1.customer_id;
    update!(s1 { created_at: ago(61) }).await?;
    let (mut s2, _) = order_with_pairs(&fx, &fx.branch, "SEG-AAAAA6", OrderStatus::Selesai, 1).await?;
    update!(s2 {
        customer_id: sleeper,
        created_at: ago(70)
    })
    .await?;
    // Cancelled orders never count.
    let (mut dead, _) = order_with_pairs(&fx, &fx.branch, "SEG-AAAAA7", OrderStatus::Batal, 1).await?;
    update!(dead {
        customer_id: newcomer.customer_id
    })
    .await?;

    let rows = app::actions::customers::customer_stats_for_shop(fx.shop.id).await?;
    let segs = |id: u64| rows.iter().find(|r| r.id == id).unwrap().segments.clone();
    use app::support::segments::Segment::*;
    assert!(segs(regular).contains(&Langganan) && segs(regular).contains(&Vip) && !segs(regular).contains(&Baru));
    assert_eq!(segs(newcomer.customer_id), vec![Baru]);
    assert!(segs(sleeper).contains(&Tidur) && !segs(sleeper).contains(&Langganan));

    app.get("/pelanggan?segmen=tidur")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_ok()
        .assert_see(&format!("/pelanggan/{sleeper}\""))
        .assert_dont_see(&format!("/pelanggan/{regular}\""));
    // Ten more days and the regular is still langganan, sleeper stays tidur.
    app.travel(laravel::time::ToSpan::days(10));
    let rows = app::actions::customers::customer_stats_for_shop(fx.shop.id).await?;
    assert!(
        rows.iter()
            .find(|r| r.id == regular)
            .unwrap()
            .segments
            .contains(&Langganan)
    );
    Ok(())
}

#[laravel::test]
async fn staff_and_online_orders_reject_bad_vouchers(app: Application) -> laravel::Result<()> {
    let fx = shop_fixture("crm-vord", "VOR", Plan::Pro).await?;
    let service = create!(app::models::Service {
        shop: &fx.shop,
        name: "Deep Clean",
        price: 40_000,
        est_days: 4,
        active: true
    })
    .await?;
    let now: Timestamp = laravel::now().into();
    let mut expired = voucher(&fx.shop, "LEWAT1").await?;
    update!(expired { expires_at: Some(now) }).await?;
    let once = voucher(&fx.shop, "SEKALI1").await?;
    let (used, _) = order_with_pairs(&fx, &fx.branch, "VOR-AAAAA1", OrderStatus::Diterima, 1).await?;
    create!(VoucherRedemption {
        shop: &fx.shop,
        voucher: &once,
        order: &used,
        customer_id: used.customer_id,
        discount: 10_000
    })
    .await?;
    let used_phone = Customer::find_or_fail(used.customer_id).await?.phone;
    assert_eq!(
        orders::preview_voucher(&fx.shop, "SEKALI1", 100_000, Some(&used_phone))
            .await?
            .err()
            .as_deref(),
        Some("Kamu sudah memakai voucher ini.")
    );
    let sid = service.id.to_string();
    let before = app::models::Order::query()
        .filter(app::models::Order::shop_id.eq(fx.shop.id))
        .count()
        .await?;

    for code in ["LEWAT1", "SEKALI1"] {
        app.post("/order/baru")
            .header("host", APP_HOST)
            .acting_as(&fx.staff)
            .form([
                ("name", "Rina Pelanggan"),
                ("phone", used_phone.as_str()),
                ("pairs[0][service_ids][]", sid.as_str()),
                ("voucher_code", code),
            ])
            .await
            .assert_invalid(&["voucher_code"]);
        app.post("/pesan")
            .header("host", support::shop_host(&fx.shop))
            .form([
                (format!("quantities[{sid}]").as_str(), "1"),
                ("delivery", "antar_sendiri"),
                ("name", "Rina Pelanggan"),
                ("phone", used_phone.as_str()),
                ("voucher_code", code),
            ])
            .await
            .assert_invalid(&["voucher_code"]);
    }
    assert_eq!(
        app::models::Order::query()
            .filter(app::models::Order::shop_id.eq(fx.shop.id))
            .count()
            .await?,
        before
    );
    Ok(())
}
