use std::io::Cursor;

use app::models::{
    Branch, Customer, DeliveryKind, Order, OrderSource, PayStatus, PaymentProof, Plan, ProofStatus, Shop, ShopMember,
    ShopRole, User,
};
use app::services::uploads::{self, MAX_UPLOAD_BYTES, UPLOADS_DISK};
use app::support::order_code::{new_order_code, new_track_token};
use app::support::order_status::OrderStatus;
use image::{ImageFormat, RgbImage};
use laravel::http::client::Attachment;
use laravel::model::{create, update};
use laravel::storage;
use laravel::testing::prelude::*;

fn make_proof_png() -> Vec<u8> {
    let img = RgbImage::from_pixel(240, 240, image::Rgb([220, 224, 222]));
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, ImageFormat::Png).expect("encode png");
    out.into_inner()
}

#[laravel::test]
async fn payment_proof_upload_updates_status_and_restricts_file_access(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(UPLOADS_DISK)?;

    let owner_a = User::factory().create().await?;
    let staff_a = User::factory().create().await?;
    let owner_b = User::factory().create().await?;
    let outsider = User::factory().create().await?;

    let shop_a = create!(Shop {
        slug: "proof-shop-a",
        name: "Proof Shop A",
        accent_color: "#16423c",
        timezone: "Asia/Jakarta",
        order_prefix: "PFA",
        plan: Plan::Pro,
    })
    .await?;
    let shop_b = create!(Shop {
        slug: "proof-shop-b",
        name: "Proof Shop B",
        accent_color: "#141414",
        timezone: "Asia/Jakarta",
        order_prefix: "PFB",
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
    })
    .await?;
    let branch_b = create!(Branch {
        shop: &shop_b,
        name: "Pusat B",
    })
    .await?;
    let cust_a = create!(Customer {
        shop: &shop_a,
        name: "Dina",
        phone: "6281234500111",
    })
    .await?;
    let cust_b = create!(Customer {
        shop: &shop_b,
        name: "Raka",
        phone: "6281234500222",
    })
    .await?;

    let order_a = create!(Order {
        shop: &shop_a,
        branch: &branch_a,
        customer: &cust_a,
        code: new_order_code("PFA"),
        track_token: new_track_token(),
        source: OrderSource::Online,
        status: OrderStatus::Diterima,
        pay_status: PayStatus::BelumBayar,
        delivery: DeliveryKind::AntarSendiri,
        subtotal: 45_000,
        total: 45_000,
    })
    .await?;

    let order_b = create!(Order {
        shop: &shop_b,
        branch: &branch_b,
        customer: &cust_b,
        code: new_order_code("PFB"),
        track_token: new_track_token(),
        source: OrderSource::Online,
        status: OrderStatus::Diterima,
        pay_status: PayStatus::BelumBayar,
        delivery: DeliveryKind::AntarSendiri,
        subtotal: 30_000,
        total: 30_000,
    })
    .await?;

    let track_a = format!("/t/{}", order_a.track_token);
    let track_b = format!("/t/{}", order_b.track_token);

    // Reject non-image and oversized files.
    app.post(format!("/t/{}/bukti", order_a.track_token))
        .header("host", "proof-shop-a.localhost:8000")
        .from(&track_a)
        .attach("proof", Attachment::from_data(b"not an image".to_vec(), "note.txt"))
        .await
        .assert_redirect_back_with_errors(&["proof"]);

    app.post(format!("/t/{}/bukti", order_a.track_token))
        .header("host", "proof-shop-a.localhost:8000")
        .from(&track_a)
        .attach(
            "proof",
            Attachment::from_data(vec![0u8; MAX_UPLOAD_BYTES + 1], "big.png"),
        )
        .await
        .assert_redirect_back_with_errors(&["proof"]);

    // Cross-shop upload attempt returns 404.
    app.post(format!("/t/{}/bukti", order_a.track_token))
        .header("host", "proof-shop-b.localhost:8000")
        .attach("proof", Attachment::from_data(make_proof_png(), "bukti.png"))
        .await
        .assert_not_found();

    // Valid upload moves pay_status to menunggu_verifikasi and stores PaymentProof.
    app.post(format!("/t/{}/bukti", order_a.track_token))
        .header("host", "proof-shop-a.localhost:8000")
        .from(&track_a)
        .attach("proof", Attachment::from_data(make_proof_png(), "bukti.png"))
        .await
        .assert_redirect_to(&track_a);

    let reloaded = Order::find_or_fail(order_a.id).await?;
    assert_eq!(reloaded.pay_status, PayStatus::MenungguVerifikasi);

    let proof = PaymentProof::first_where(PaymentProof::order_id.eq(order_a.id))
        .await?
        .expect("payment proof row should exist");
    assert_eq!(proof.shop_id, shop_a.id);
    assert_eq!(proof.status, ProofStatus::Menunggu);
    assert!(proof.path.starts_with("proof/"));
    disk.assert_exists(&proof.path).await;

    // Tracking page shows menunggu verifikasi and never leaks private proof path.
    app.get(&track_a)
        .header("host", "proof-shop-a.localhost:8000")
        .await
        .assert_ok()
        .assert_see("Menunggu verifikasi toko")
        .assert_dont_see("Upload bukti bayar")
        .assert_dont_see(&proof.path);

    // Duplicate upload while menunggu_verifikasi is rejected.
    app.post(format!("/t/{}/bukti", order_a.track_token))
        .header("host", "proof-shop-a.localhost:8000")
        .from(&track_a)
        .attach("proof", Attachment::from_data(make_proof_png(), "bukti2.png"))
        .await
        .assert_redirect_back_with_errors(&["proof"]);

    // Private file access checks on /files/proof/{name}:
    let proof_url = uploads::image_url(&proof.path);

    // 1. Unauthenticated -> 404.
    app.get(&proof_url)
        .header("host", "app.localhost:8000")
        .await
        .assert_not_found();

    // 2. Cross-tenant (Shop B owner) -> 404.
    app.get(&proof_url)
        .acting_as(&owner_b)
        .header("host", "app.localhost:8000")
        .await
        .assert_not_found();

    // 3. Non-member outsider -> 404.
    app.get(&proof_url)
        .acting_as(&outsider)
        .header("host", "app.localhost:8000")
        .await
        .assert_not_found();

    // 4. Shop A owner & staff -> 200 WebP with private, no-store.
    app.get(&proof_url)
        .acting_as(&owner_a)
        .header("host", "app.localhost:8000")
        .await
        .assert_ok()
        .assert_header("content-type", "image/webp")
        .assert_header("cache-control", "private, no-store")
        .assert_header("x-content-type-options", "nosniff");

    app.get(&proof_url)
        .acting_as(&staff_a)
        .header("host", "app.localhost:8000")
        .await
        .assert_ok();

    // Verify rejected proof reason appears on /t/{token} and allows re-upload.
    let mut proof_row = proof;
    update!(proof_row {
        status: ProofStatus::Ditolak,
        reject_reason: Some("Nominal transfer kurang Rp10.000".to_owned()),
    })
    .await?;
    let mut ord_a = reloaded;
    update!(ord_a {
        pay_status: PayStatus::BelumBayar,
    })
    .await?;

    app.get(format!("/t/{}", order_a.track_token))
        .header("host", "proof-shop-a.localhost:8000")
        .await
        .assert_ok()
        .assert_see("Bukti sebelumnya ditolak")
        .assert_see("Nominal transfer kurang Rp10.000")
        .assert_see("Upload bukti bayar");

    // Rate limiting check on /t/{token}/bukti (11th request throttled with 429).
    for _ in 0..10 {
        app.post(format!("/t/{}/bukti", order_b.track_token))
            .header("host", "proof-shop-b.localhost:8000")
            .with_ip([198, 51, 100, 42])
            .from(&track_b)
            .attach("proof", Attachment::from_data(b"bad".to_vec(), "bad.txt"))
            .await;
    }
    app.post(format!("/t/{}/bukti", order_b.track_token))
        .header("host", "proof-shop-b.localhost:8000")
        .with_ip([198, 51, 100, 42])
        .from(&track_b)
        .attach("proof", Attachment::from_data(make_proof_png(), "bukti.png"))
        .await
        .assert_status(429);

    Ok(())
}
