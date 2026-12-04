use app::actions::{audit, orders, payments};
use app::models::{
    AuditLog, Branch, Customer, DeliveryKind, Order, OrderSource, PayStatus, PaymentProof, Plan, ProofStatus, Service,
    Shop, ShopMember, ShopRole, User,
};
use app::support::order_code::{new_order_code, new_track_token};
use app::support::order_status::OrderStatus;
use app::support::tenant::ShopScope;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn payment_verification_queue_three_paths_audit_logs_and_tenant_isolation(
    app: Application,
) -> laravel::Result<()> {
    let owner_a = User::factory().create().await?;
    let staff_a = User::factory().create().await?;
    let owner_b = User::factory().create().await?;

    let shop_a = create!(Shop {
        slug: "pay-queue-a",
        name: "Pay Queue A",
        accent_color: "#16423c",
        timezone: "Asia/Jakarta",
        order_prefix: "PQA",
        plan: Plan::Pro,
    })
    .await?;
    let shop_b = create!(Shop {
        slug: "pay-queue-b",
        name: "Pay Queue B",
        accent_color: "#141414",
        timezone: "Asia/Jakarta",
        order_prefix: "PQB",
        plan: Plan::Pro,
    })
    .await?;

    create!(ShopMember {
        shop: &shop_a,
        user: &owner_a,
        role: ShopRole::Owner,
    })
    .await?;
    create!(ShopMember {
        shop: &shop_a,
        user: &staff_a,
        role: ShopRole::Staf,
    })
    .await?;
    create!(ShopMember {
        shop: &shop_b,
        user: &owner_b,
        role: ShopRole::Owner,
    })
    .await?;

    let branch_a = create!(Branch {
        shop: &shop_a,
        name: "Pusat A",
        whatsapp: Some("628111111111".to_owned()),
    })
    .await?;
    let branch_b = create!(Branch {
        shop: &shop_b,
        name: "Pusat B",
        whatsapp: Some("628222222222".to_owned()),
    })
    .await?;

    let _svc_a = create!(Service {
        shop: &shop_a,
        name: "Deep Clean",
        price: 45_000,
        est_days: 3,
        active: true,
    })
    .await?;

    let cust_1 = create!(Customer {
        shop: &shop_a,
        name: "Pelanggan Pertama",
        phone: "6281234561001",
    })
    .await?;
    let cust_2 = create!(Customer {
        shop: &shop_a,
        name: "Pelanggan Kedua",
        phone: "6281234561002",
    })
    .await?;
    let cust_cash = create!(Customer {
        shop: &shop_a,
        name: "Pelanggan Tunai",
        phone: "6281234561003",
    })
    .await?;
    let cust_b = create!(Customer {
        shop: &shop_b,
        name: "Pelanggan Toko B",
        phone: "6281234561004",
    })
    .await?;

    let order_1 = create!(Order {
        shop: &shop_a,
        branch: &branch_a,
        customer: &cust_1,
        code: new_order_code("PQA"),
        track_token: new_track_token(),
        source: OrderSource::Toko,
        status: OrderStatus::Diterima,
        pay_status: PayStatus::BelumBayar,
        delivery: DeliveryKind::AntarSendiri,
        subtotal: 45_000,
        total: 45_000,
    })
    .await?;
    let order_2 = create!(Order {
        shop: &shop_a,
        branch: &branch_a,
        customer: &cust_2,
        code: new_order_code("PQA"),
        track_token: new_track_token(),
        source: OrderSource::Toko,
        status: OrderStatus::Diterima,
        pay_status: PayStatus::BelumBayar,
        delivery: DeliveryKind::AntarSendiri,
        subtotal: 60_000,
        total: 60_000,
    })
    .await?;
    let order_cash = create!(Order {
        shop: &shop_a,
        branch: &branch_a,
        customer: &cust_cash,
        code: new_order_code("PQA"),
        track_token: new_track_token(),
        source: OrderSource::Toko,
        status: OrderStatus::Diterima,
        pay_status: PayStatus::BelumBayar,
        delivery: DeliveryKind::AntarSendiri,
        subtotal: 35_000,
        total: 35_000,
    })
    .await?;
    let order_b = create!(Order {
        shop: &shop_b,
        branch: &branch_b,
        customer: &cust_b,
        code: new_order_code("PQB"),
        track_token: new_track_token(),
        source: OrderSource::Toko,
        status: OrderStatus::Diterima,
        pay_status: PayStatus::BelumBayar,
        delivery: DeliveryKind::AntarSendiri,
        subtotal: 30_000,
        total: 30_000,
    })
    .await?;

    // Guest is redirected to login.
    app.get("/pembayaran")
        .header("host", "app.localhost:8000")
        .await
        .assert_redirect_to("/masuk");

    // Submit payment proofs at different timestamps to test FIFO order.
    app.freeze_time();
    assert!(
        payments::submit_payment_proof(shop_a.id, &order_1.track_token, "proof/AAAAAAAAAAAAAAAAAAAAAAAA.webp")
            .await?
            .is_ok()
    );
    app.travel(5.minutes());
    assert!(
        payments::submit_payment_proof(shop_a.id, &order_2.track_token, "proof/BBBBBBBBBBBBBBBBBBBBBBBB.webp")
            .await?
            .is_ok()
    );
    assert!(
        payments::submit_payment_proof(shop_b.id, &order_b.track_token, "proof/CCCCCCCCCCCCCCCCCCCCCCCC.webp")
            .await?
            .is_ok()
    );

    let scope_a = ShopScope::for_user(&owner_a, shop_a.id).await?;
    let scope_b = ShopScope::for_user(&owner_b, shop_b.id).await?;

    let queue_a = payments::list_pending_payments(&scope_a, 50).await?;
    assert_eq!(
        queue_a.iter().map(|r| r.order_id).collect::<Vec<_>>(),
        vec![order_1.id, order_2.id],
        "pending verification queue must be oldest first (FIFO)"
    );

    let page = app
        .get("/pembayaran")
        .acting_as(&staff_a)
        .header("host", "app.localhost:8000")
        .await;
    page.assert_ok()
        .assert_see(&order_1.code)
        .assert_see(&order_2.code)
        .assert_see("Rp45.000")
        .assert_see("Rp60.000")
        .assert_see("Rp35.000")
        .assert_dont_see(&order_b.code);

    let body = page.text();
    let pos_1 = body.find(&order_1.code).expect("order_1 in HTML");
    let pos_2 = body.find(&order_2.code).expect("order_2 in HTML");
    assert!(pos_1 < pos_2, "oldest proof must render above newer proof");

    // Cross-tenant isolation: Shop B owner probing Shop A orders gets 404.
    app.post(format!("/pembayaran/{}/lunas", order_1.id))
        .acting_as(&owner_b)
        .header("host", "app.localhost:8000")
        .await
        .assert_not_found();
    app.post(format!("/pembayaran/{}/tolak", order_2.id))
        .acting_as(&owner_b)
        .header("host", "app.localhost:8000")
        .form([("reason", "Coba tolak lintas toko")])
        .await
        .assert_not_found();
    app.post(format!("/pembayaran/{}/tunai", order_cash.id))
        .acting_as(&owner_b)
        .header("host", "app.localhost:8000")
        .await
        .assert_not_found();

    // Path 1: Approve proof by Pro staff -> pay_status = lunas + audit log.
    app.post(format!("/pembayaran/{}/lunas", order_1.id))
        .acting_as(&staff_a)
        .header("host", "app.localhost:8000")
        .await
        .assert_redirect_to("/pembayaran");

    let ord1_after = Order::find_or_fail(order_1.id).await?;
    assert_eq!(ord1_after.pay_status, PayStatus::Lunas);
    assert!(ord1_after.paid_at.is_some());

    let proof1 = PaymentProof::first_where(PaymentProof::order_id.eq(order_1.id))
        .await?
        .unwrap();
    assert_eq!(proof1.status, ProofStatus::Disetujui);
    assert_eq!(proof1.verified_by, Some(staff_a.id));
    assert!(proof1.verified_at.is_some());

    // Path 2: Reject proof requires non-empty reason (3..=255 chars), returns order to belum_bayar.
    app.post(format!("/pembayaran/{}/tolak", order_2.id))
        .acting_as(&owner_a)
        .header("host", "app.localhost:8000")
        .from("/pembayaran")
        .form([("reason", "  ")])
        .await
        .assert_redirect_back_with_errors(&["reason"]);

    app.post(format!("/pembayaran/{}/tolak", order_2.id))
        .acting_as(&owner_a)
        .header("host", "app.localhost:8000")
        .form([("reason", "Nominal transfer tidak sesuai tagihan")])
        .await
        .assert_redirect_to("/pembayaran");

    let ord2_after = Order::find_or_fail(order_2.id).await?;
    assert_eq!(ord2_after.pay_status, PayStatus::BelumBayar);
    let proof2 = PaymentProof::first_where(PaymentProof::order_id.eq(order_2.id))
        .await?
        .unwrap();
    assert_eq!(proof2.status, ProofStatus::Ditolak);
    assert_eq!(
        proof2.reject_reason.as_deref(),
        Some("Nominal transfer tidak sesuai tagihan")
    );

    // Path 3: Direct cash settlement without proof.
    app.post(format!("/pembayaran/{}/tunai", order_cash.id))
        .acting_as(&staff_a)
        .header("host", "app.localhost:8000")
        .await
        .assert_redirect_to("/pembayaran");

    let cash_after = Order::find_or_fail(order_cash.id).await?;
    assert_eq!(cash_after.pay_status, PayStatus::Lunas);
    assert!(cash_after.paid_at.is_some());

    // Additional audit log triggers: price change, shop cancel, and settings update.
    let incoming_order = create!(Order {
        shop: &shop_a,
        branch: &branch_a,
        customer: &cust_1,
        code: new_order_code("PQA"),
        track_token: new_track_token(),
        source: OrderSource::Online,
        status: OrderStatus::MenungguKonfirmasi,
        pay_status: PayStatus::BelumBayar,
        delivery: DeliveryKind::AntarSendiri,
        subtotal: 45_000,
        total: 45_000,
    })
    .await?;

    app.post(format!("/order/{}/terima", incoming_order.id))
        .acting_as(&owner_a)
        .header("host", "app.localhost:8000")
        .form([
            ("change_price", "true"),
            ("subtotal", "55000"),
            ("reason", "Noda jamur berat di kanvas"),
        ])
        .await
        .assert_redirect_to("/order/masuk");

    app.post(format!("/order/{}/status", incoming_order.id))
        .acting_as(&staff_a)
        .header("host", "app.localhost:8000")
        .form([("status", "batal")])
        .await
        .assert_redirect_to("/order");

    app.post("/profil")
        .acting_as(&owner_a)
        .header("host", "app.localhost:8000")
        .form([
            ("name", "Pay Queue A Updated"),
            ("accent_color", "#16423c"),
            ("order_prefix", "PQA"),
            ("whatsapp", "08111111111"),
        ])
        .await
        .assert_redirect_to("/profil");

    let logs_a = audit::list_for_shop(&scope_a, 50).await?;
    let actions: Vec<&str> = logs_a.iter().map(|l| l.action.as_str()).collect();
    assert!(actions.contains(&"payment.confirm"));
    assert!(actions.contains(&"payment.reject_proof"));
    assert!(actions.contains(&"payment.confirm_cash"));
    assert!(actions.contains(&"order.price_change"));
    assert!(actions.contains(&"order.cancel"));
    assert!(actions.contains(&"settings.update"));

    let confirm_log = logs_a.iter().find(|l| l.action == "payment.confirm").unwrap();
    assert_eq!(confirm_log.actor_user_id, Some(staff_a.id));
    assert_eq!(confirm_log.target_type, "order");
    assert_eq!(confirm_log.target_id, order_1.id.to_string());

    let cancel_log = logs_a.iter().find(|l| l.action == "order.cancel").unwrap();
    assert_eq!(cancel_log.actor_user_id, Some(staff_a.id));
    assert_eq!(cancel_log.target_id, incoming_order.id.to_string());

    let settings_log = logs_a.iter().find(|l| l.action == "settings.update").unwrap();
    assert_eq!(settings_log.actor_user_id, Some(owner_a.id));

    // Staff cannot list owner-only audit logs; Shop B sees zero Shop A audit logs.
    let staff_scope = ShopScope::for_user(&staff_a, shop_a.id).await?;
    assert!(audit::list_for_shop(&staff_scope, 50).await.is_err());
    assert_eq!(AuditLog::for_shop(&scope_b).count().await?, 0);

    // Unused order_b check: confirm_payment_proof returns NotFound when called with scope_a.
    assert!(!orders::accept_order(&scope_b, order_1.id, None).await?);

    Ok(())
}
