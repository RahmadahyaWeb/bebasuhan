mod support;

use std::io::Cursor;

use app::actions::billing;
use app::jobs::{ExpireInvoicesJob, ProcessWaQueueJob};
use app::mail::InvoiceProofAlertMail;
use app::models::{Branch, InvoiceStatus, Plan, ProPeriod, SubscriptionPayment, WaMessage, WaMessageStatus};
use app::services::qris::crc16;
use app::services::uploads::UPLOADS_DISK;
use image::{ImageFormat, RgbImage};
use laravel::http::client::{self, Attachment};
use laravel::mail;
use laravel::model::create;
use laravel::storage;
use laravel::stream::TryStreamExt;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use support::{APP_HOST, ShopFixture, shop_fixture};

fn tlv(tag: &str, value: &str) -> String {
    format!("{tag}{:02}{value}", value.len())
}

fn platform_qris() -> String {
    let merchant = format!("{}{}", tlv("00", "ID.CO.QRIS.WWW"), tlv("01", "936000000000000009"));
    let body = format!(
        "{}{}{}{}{}{}{}{}6304",
        tlv("00", "01"),
        tlv("01", "11"),
        tlv("26", &merchant),
        tlv("52", "7372"),
        tlv("53", "360"),
        tlv("58", "ID"),
        tlv("59", "BEBASUHAN"),
        tlv("60", "BANJARMASIN"),
    );
    format!("{body}{}", crc16(&body))
}

fn billing_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("FONNTE_TOKEN", "primary-token-123"),
            ("SUPER_ADMIN_EMAIL", "admin@bebasuhan.com"),
            ("SUPER_ADMIN_WA_PHONE", "081200001111"),
            ("JANJIYAN_QRIS_STATIC", platform_qris().as_str()),
            ("JANJIYAN_BANK_NAME", "BCA"),
            ("JANJIYAN_BANK_ACCOUNT", "1234567890"),
            ("JANJIYAN_BANK_HOLDER", "PT Bebasuhan Digital"),
        ])
        .create()
}

fn proof_png() -> Vec<u8> {
    let img = RgbImage::from_pixel(240, 240, image::Rgb([220, 224, 222]));
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, ImageFormat::Png).expect("encode png");
    out.into_inner()
}

async fn create_invoice(app: &Application, fx: &ShopFixture, form: &[(&str, &str)]) -> laravel::testing::TestResponse {
    app.post("/langganan/tagihan")
        .header("host", APP_HOST)
        .from("/langganan")
        .acting_as(&fx.owner)
        .form(form.to_vec())
        .await
}

async fn upload_proof(app: &Application, fx: &ShopFixture, invoice_id: u64) -> laravel::testing::TestResponse {
    app.post(format!("/langganan/tagihan/{invoice_id}/bukti"))
        .header("host", APP_HOST)
        .from("/langganan")
        .acting_as(&fx.owner)
        .attach("proof", Attachment::from_data(proof_png(), "bukti.png"))
        .await
}

async fn invoices(fx: &ShopFixture) -> laravel::Result<Vec<SubscriptionPayment>> {
    SubscriptionPayment::query()
        .filter(SubscriptionPayment::shop_id.eq(fx.shop.id))
        .order_by(SubscriptionPayment::id.asc())
        .get()
        .await
}

#[laravel::test(app = billing_app)]
async fn price_and_total_come_from_the_server_never_the_form(app: Application) -> laravel::Result<()> {
    app.travel_to("2027-03-15T02:00:00Z".parse::<Timestamp>()?);
    let fx = shop_fixture("tagihan-harga", "TGH", Plan::Gratis).await?;
    create!(Branch {
        shop: &fx.shop,
        name: "Cabang Dua",
    })
    .await?;

    // Tampered price fields are ignored; branch count below the shop's 2 branches is refused.
    create_invoice(&app, &fx, &[("period", "bulanan"), ("branch_count", "1")])
        .await
        .assert_invalid_messages(&[("branch_count", "minimal 2 (cabang toko sekarang), maksimal 50")]);
    for bad in [
        [("period", "mingguan"), ("branch_count", "2")],
        [("period", "bulanan"), ("branch_count", "2.5")],
        [("period", "bulanan"), ("branch_count", "51")],
    ] {
        create_invoice(&app, &fx, &bad)
            .await
            .assert_redirect_back_with_errors(&["branch_count"]);
    }
    assert!(invoices(&fx).await?.is_empty());

    create_invoice(
        &app,
        &fx,
        &[
            ("period", "bulanan"),
            ("branch_count", "2"),
            ("total", "1"),
            ("unit_price", "1"),
        ],
    )
    .await
    .assert_redirect_to("/langganan");
    let monthly = invoices(&fx).await?.remove(0);
    assert_eq!(
        (monthly.unit_price, monthly.total, monthly.branch_count),
        (129_000, 258_000, 2)
    );
    assert_eq!(monthly.period, ProPeriod::Bulanan);
    assert_eq!(monthly.created_by, Some(fx.owner.id));
    assert!(monthly.number.starts_with("BSH-2703-"));
    assert_eq!(monthly.expires_at, "2027-03-18T02:00:00Z".parse::<Timestamp>()?);

    // A new choice replaces the unpaid invoice; yearly is 10 × monthly per branch.
    create_invoice(&app, &fx, &[("period", "tahunan"), ("branch_count", "3")])
        .await
        .assert_redirect_to("/langganan");
    let all = invoices(&fx).await?;
    assert_eq!(all[0].status, InvoiceStatus::Kedaluwarsa);
    assert_eq!((all[1].unit_price, all[1].total), (1_290_000, 3_870_000));
    assert_eq!(all[1].status, InvoiceStatus::MenungguBayar);

    app.get("/langganan")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_ok()
        .assert_see(&format!("Tagihan {}", all[1].number))
        .assert_see("Rp3.870.000")
        .assert_see("Rp1.290.000 × 3 cabang")
        .assert_see("Scan QRIS")
        .assert_see("BEBASUHAN · nominal sudah terisi")
        .assert_see("Atau transfer bank")
        .assert_see("1234567890")
        .assert_see("Ubah pilihan tagihan")
        .assert_see("data-price-bulanan=\"129000\"");
    Ok(())
}

#[laravel::test(app = billing_app)]
async fn invoice_number_uses_the_jakarta_month(app: Application) -> laravel::Result<()> {
    // 30 Nov 18:00 UTC is already 1 Dec in Jakarta.
    app.travel_to("2026-11-30T18:00:00Z".parse::<Timestamp>()?);
    let number = billing::new_invoice_number(laravel::now().into());
    assert!(number.starts_with("BSH-2612-"), "{number}");
    assert_eq!(number.len(), 15);
    assert!(
        number[9..]
            .bytes()
            .all(|b| app::support::order_code::CODE_ALPHABET.contains(&b))
    );
    assert_ne!(number, billing::new_invoice_number(laravel::now().into()));
    Ok(())
}

#[laravel::test(app = billing_app)]
async fn proof_upload_alerts_the_super_admin_and_stays_inside_the_shop(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(UPLOADS_DISK)?;
    let mail = mail::fake();
    let fx = shop_fixture("tagihan-a", "TGA", Plan::Gratis).await?;
    let other = shop_fixture("tagihan-b", "TGB", Plan::Pro).await?;

    create_invoice(&app, &fx, &[("period", "tahunan"), ("branch_count", "1")])
        .await
        .assert_redirect();
    let inv = invoices(&fx).await?.remove(0);

    // Another shop's owner and this shop's staff cannot touch the invoice.
    app.post(format!("/langganan/tagihan/{}/bukti", inv.id))
        .header("host", APP_HOST)
        .acting_as(&other.owner)
        .attach("proof", Attachment::from_data(proof_png(), "bukti.png"))
        .await
        .assert_not_found();
    app.post(format!("/langganan/tagihan/{}/bukti", inv.id))
        .header("host", APP_HOST)
        .acting_as(&fx.staff)
        .attach("proof", Attachment::from_data(proof_png(), "bukti.png"))
        .await
        .assert_status(403);
    app.post("/langganan/tagihan")
        .header("host", APP_HOST)
        .acting_as(&fx.staff)
        .form([("period", "bulanan"), ("branch_count", "1")])
        .await
        .assert_status(403);
    let left: Vec<String> = storage::disk(UPLOADS_DISK)?.files("billing").try_collect().await?;
    assert!(left.is_empty(), "failed uploads leave no file behind: {left:?}");
    mail.assert_nothing_sent();

    upload_proof(&app, &fx, inv.id).await.assert_redirect_to("/langganan");
    let inv = SubscriptionPayment::find(inv.id).await?.expect("invoice");
    assert_eq!(inv.status, InvoiceStatus::MenungguVerifikasi);
    let key = inv.proof_path.clone().expect("proof path");
    assert!(key.starts_with("billing/"));
    let stored: Vec<String> = storage::disk(UPLOADS_DISK)?.files("billing").try_collect().await?;
    assert_eq!(stored, vec![key.clone()]);

    mail.assert_sent_times::<InvoiceProofAlertMail>(1);
    mail.assert_sent_where::<InvoiceProofAlertMail>(|sent| {
        let m = sent.mailable();
        sent.has_to("admin@bebasuhan.com")
            && m.number == inv.number
            && m.total == "Rp1.290.000"
            && m.admin_url.starts_with("http://admin.localhost")
    });
    app.assert_database_has(
        "wa_messages",
        json!({
            "shop_id": fx.shop.id,
            "to_phone": "6281200001111",
            "kind": "system_alert",
            "body": format!(
                "[Bebasuhan] Bukti bayar tagihan {} dari Fase Lima Clean: Rp1.290.000 (Tahunan, 1 cabang). Cek mutasi lalu aktifkan di panel admin.",
                inv.number
            ),
        }),
    )
    .await;
    // The alert really goes out from a Free shop (no plan or opt-in gate on system alerts).
    let http = client::fake().with("api.fonnte.com/send", json!({ "status": true, "id": "admin-1" }));
    app.job(ProcessWaQueueJob {
        max_batch: Some(5),
        skip_sleep: true,
    })
    .await
    .assert_succeeded();
    http.assert_sent_count(1);
    let alert = WaMessage::query()
        .filter(WaMessage::shop_id.eq(fx.shop.id))
        .first_or_fail()
        .await?;
    assert_eq!(alert.status, WaMessageStatus::Sent);

    // A second upload and a new invoice are refused while the proof is under review.
    upload_proof(&app, &fx, inv.id)
        .await
        .assert_redirect_back_with_errors(&["proof"]);
    create_invoice(&app, &fx, &[("period", "bulanan"), ("branch_count", "1")])
        .await
        .assert_invalid_messages(&[("branch_count", "sedang dicek")]);
    app.get("/langganan")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_ok()
        .assert_see("Bukti bayar sedang dicek")
        .assert_dont_see("Buat tagihan");

    // The proof file opens only for this shop's owner.
    let url = format!("/files/{key}");
    app.get(&url)
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_ok();
    app.get(&url)
        .header("host", APP_HOST)
        .acting_as(&other.owner)
        .await
        .assert_not_found();
    app.get(&url)
        .header("host", APP_HOST)
        .acting_as(&fx.staff)
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test(app = billing_app)]
async fn unpaid_invoices_expire_after_three_days_but_proofs_under_review_do_not(
    app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake(UPLOADS_DISK)?;
    let _mail = mail::fake();
    let unpaid = shop_fixture("tagihan-basi", "TGX", Plan::Gratis).await?;
    let paid = shop_fixture("tagihan-cek", "TGY", Plan::Gratis).await?;
    app.travel_to("2026-12-06T03:00:00Z".parse::<Timestamp>()?);

    create_invoice(&app, &unpaid, &[("period", "bulanan"), ("branch_count", "1")])
        .await
        .assert_redirect();
    create_invoice(&app, &paid, &[("period", "bulanan"), ("branch_count", "1")])
        .await
        .assert_redirect();
    let stale = invoices(&unpaid).await?.remove(0);
    assert_eq!(stale.expires_at, "2026-12-09T03:00:00Z".parse::<Timestamp>()?);
    upload_proof(&app, &paid, invoices(&paid).await?[0].id)
        .await
        .assert_redirect_to("/langganan");

    // One minute before the deadline it is still payable and the job leaves it alone.
    app.travel_to("2026-12-09T02:59:00Z".parse::<Timestamp>()?);
    app.job(ExpireInvoicesJob).await.assert_succeeded();
    assert_eq!(invoices(&unpaid).await?[0].status, InvoiceStatus::MenungguBayar);

    // Past the deadline the page already treats it as expired and the upload is refused, before the job runs.
    app.travel_to("2026-12-09T03:00:01Z".parse::<Timestamp>()?);
    app.get("/langganan")
        .header("host", APP_HOST)
        .acting_as(&unpaid.owner)
        .await
        .assert_ok()
        .assert_see("Kedaluwarsa")
        .assert_see("Upgrade ke Pro")
        .assert_dont_see("Upload bukti bayar");
    upload_proof(&app, &unpaid, stale.id)
        .await
        .assert_invalid_messages(&[("proof", "sudah kedaluwarsa")]);

    app.job(ExpireInvoicesJob).await.assert_succeeded();
    assert_eq!(invoices(&unpaid).await?[0].status, InvoiceStatus::Kedaluwarsa);
    assert_eq!(invoices(&paid).await?[0].status, InvoiceStatus::MenungguVerifikasi);
    Ok(())
}

#[laravel::test(app = billing_app)]
async fn proof_uploads_are_rate_limited_per_shop(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(UPLOADS_DISK)?;
    let _mail = mail::fake();
    let fx = shop_fixture("tagihan-limit", "TGL", Plan::Gratis).await?;
    create_invoice(&app, &fx, &[("period", "bulanan"), ("branch_count", "1")])
        .await
        .assert_redirect();
    let id = invoices(&fx).await?[0].id;

    upload_proof(&app, &fx, id).await.assert_redirect_to("/langganan");
    for _ in 0..4 {
        upload_proof(&app, &fx, id)
            .await
            .assert_invalid_messages(&[("proof", "sudah tidak menunggu pembayaran")]);
    }
    upload_proof(&app, &fx, id)
        .await
        .assert_redirect_back_with_errors(&["proof"])
        .assert_invalid_messages(&[("proof", "Terlalu banyak percobaan upload bukti")]);
    Ok(())
}
