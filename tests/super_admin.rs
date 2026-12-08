mod support;

use std::io::Cursor;

use app::actions::admin::{extend_pro_until, mask_phone};
use app::actions::wa_customer::enqueue_customer_order_notice;
use app::mail::StandeeRequestAlertMail;
use app::models::{
    AuditLog, Customer, InvoiceStatus, Plan, PlatformSetting, PlatformWaTemplate, ProPeriod, Shop, StandeeRequest,
    StandeeStatus, SubscriptionPayment, User, WaOptin, WaOptinStatus, WaSlot, WebhookLog,
};
use app::services::uploads::UPLOADS_DISK;
use app::support::order_status::OrderStatus;
use app::support::wa_templates::CustomerNoticeEvent;
use image::{ImageFormat, RgbImage};
use laravel::http::client::Attachment;
use laravel::mail;
use laravel::model::{create, update};
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use support::{APP_HOST, ShopFixture, order_with_pairs, shop_fixture, shop_host};

const ADMIN: &str = "http://admin.localhost:8000";

fn admin_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("SUPER_ADMIN_EMAIL", "admin@bebasuhan.com"),
            ("SUPER_ADMIN_WA_PHONE", "081200001111"),
        ])
        .create()
}

fn ts(raw: &str) -> Timestamp {
    raw.parse().expect("timestamp")
}

async fn admin_user() -> laravel::Result<User> {
    User::factory().admin().create().await
}

async fn pending_invoice(
    fx: &ShopFixture,
    period: ProPeriod,
    status: InvoiceStatus,
) -> laravel::Result<SubscriptionPayment> {
    let n = laravel::str::uuid().simple().to_string();
    let now: Timestamp = laravel::now().into();
    create!(SubscriptionPayment {
        shop_id: fx.shop.id,
        number: format!("BSH-2611-{}", &n[..6].to_uppercase()),
        period,
        branch_count: 1,
        unit_price: 129_000,
        total: 129_000,
        status,
        proof_path: Some(format!("billing/{}.webp", &n[..22])),
        proof_uploaded_at: Some(now),
        expires_at: ts("2030-01-01T00:00:00Z"),
        created_by: Some(fx.owner.id),
    })
    .await
}

async fn shop_row(fx: &ShopFixture) -> laravel::Result<Shop> {
    Shop::find_or_fail(fx.shop.id).await
}

async fn admin_logs(action: &str) -> laravel::Result<Vec<AuditLog>> {
    AuditLog::query().filter(AuditLog::action.eq(action)).get().await
}

#[laravel::test(app = admin_app)]
async fn every_admin_route_rejects_guests_owners_and_unverified_admins(app: Application) -> laravel::Result<()> {
    let fx = shop_fixture("sa-akses", "SAA", Plan::Gratis).await?;
    let admin = admin_user().await?;
    let unverified = User::factory().admin().unverified().create().await?;
    let inv = pending_invoice(&fx, ProPeriod::Bulanan, InvoiceStatus::MenungguVerifikasi).await?;
    let shop = fx.shop.id;
    let gets = [
        "/".to_owned(),
        format!("/toko/{shop}"),
        "/tagihan".to_owned(),
        "/standee".to_owned(),
        "/wa".to_owned(),
        "/audit".to_owned(),
    ];
    let posts = [
        format!("/toko/{shop}/paket"),
        format!("/toko/{shop}/tangguhkan"),
        format!("/toko/{shop}/aktifkan"),
        format!("/tagihan/{}/aktifkan", inv.id),
        format!("/tagihan/{}/tolak", inv.id),
        "/standee/1".to_owned(),
        "/wa/nomor".to_owned(),
        "/wa/batas".to_owned(),
        "/wa/template".to_owned(),
    ];

    for path in &gets {
        let url = format!("{ADMIN}{path}");
        app.get(&url).await.assert_redirect_to("/masuk");
        app.get(&url).acting_as(&fx.owner).await.assert_forbidden();
        app.get(&url).acting_as(&unverified).await.assert_forbidden();
        app.get(&url).acting_as(&admin).await.assert_ok();
    }
    for path in &posts {
        let url = format!("{ADMIN}{path}");
        let form = [
            ("reason", "Alasan cukup"),
            ("change", "perpanjang_bulan"),
            ("slot", "backup"),
        ];
        app.post(&url).form(form).await.assert_redirect_to("/masuk");
        app.post(&url).acting_as(&fx.owner).form(form).await.assert_forbidden();
        app.post(&url)
            .acting_as(&unverified)
            .form(form)
            .await
            .assert_forbidden();
    }
    // Nothing changed, and the admin pages do not exist on the app host.
    assert_eq!(shop_row(&fx).await?.plan, Plan::Gratis);
    assert!(!shop_row(&fx).await?.is_suspended());
    assert_eq!(
        SubscriptionPayment::find_or_fail(inv.id).await?.status,
        InvoiceStatus::MenungguVerifikasi
    );
    assert!(
        AuditLog::query()
            .filter(AuditLog::action.starts_with("admin."))
            .get()
            .await?
            .is_empty()
    );
    app.get("/tagihan")
        .header("host", APP_HOST)
        .acting_as(&admin)
        .await
        .assert_not_found();
    Ok(())
}

#[test]
fn pro_end_extends_from_the_old_end_or_from_now_and_clamps_month_ends() {
    let now = ts("2026-11-29T05:00:00Z");
    let cases = [
        (None, ProPeriod::Bulanan, "2026-12-29T05:00:00Z"),
        (Some("2026-12-10T00:00:00Z"), ProPeriod::Bulanan, "2027-01-10T00:00:00Z"),
        (Some("2026-11-01T00:00:00Z"), ProPeriod::Bulanan, "2026-12-29T05:00:00Z"),
        (Some("2026-12-10T00:00:00Z"), ProPeriod::Tahunan, "2027-12-10T00:00:00Z"),
        (Some("2027-01-31T10:00:00Z"), ProPeriod::Bulanan, "2027-02-28T10:00:00Z"),
        (Some("2028-01-31T10:00:00Z"), ProPeriod::Bulanan, "2028-02-29T10:00:00Z"),
        (Some("2027-03-31T10:00:00Z"), ProPeriod::Bulanan, "2027-04-30T10:00:00Z"),
    ];
    for (current, period, expected) in cases {
        assert_eq!(
            extend_pro_until(current.map(ts), period, now),
            ts(expected),
            "{current:?} {period:?}"
        );
    }
}

#[laravel::test(app = admin_app)]
async fn approving_extends_pro_exactly_and_tells_the_owner_once(app: Application) -> laravel::Result<()> {
    let admin = admin_user().await?;
    // Monthly and yearly, with Pro still running and with Pro already over.
    let cases = [
        (
            "sa-bln-aktif",
            ProPeriod::Bulanan,
            Some("2026-12-10T00:00:00Z"),
            "2027-01-10T00:00:00Z",
            "10 Jan 2027",
        ),
        (
            "sa-thn-aktif",
            ProPeriod::Tahunan,
            Some("2026-12-10T00:00:00Z"),
            "2027-12-10T00:00:00Z",
            "10 Des 2027",
        ),
        (
            "sa-bln-habis",
            ProPeriod::Bulanan,
            Some("2026-10-01T00:00:00Z"),
            "2026-12-29T05:00:00Z",
            "29 Des 2026",
        ),
        (
            "sa-thn-habis",
            ProPeriod::Tahunan,
            Some("2026-10-01T00:00:00Z"),
            "2027-11-29T05:00:00Z",
            "29 Nov 2027",
        ),
        (
            "sa-thn-baru",
            ProPeriod::Tahunan,
            None,
            "2027-11-29T05:00:00Z",
            "29 Nov 2027",
        ),
    ];
    for (i, (slug, period, current, expected, label)) in cases.into_iter().enumerate() {
        app.travel_to(ts("2026-11-29T05:00:00Z"));
        let mut fx = shop_fixture(slug, &format!("SB{i}"), Plan::Gratis).await?;
        let still_pro = current.is_some_and(|c| ts(c) > ts("2026-11-29T05:00:00Z"));
        update!(fx.shop {
            plan: if still_pro { Plan::Pro } else { Plan::Gratis },
            pro_until: current.map(ts),
            owner_wa_phone: Some("6281200009999".to_owned()),
        })
        .await?;
        let inv = pending_invoice(&fx, period, InvoiceStatus::MenungguVerifikasi).await?;

        app.post(format!("{ADMIN}/tagihan/{}/aktifkan", inv.id))
            .acting_as(&admin)
            .await
            .assert_redirect_to("/tagihan")
            .assert_session_has("status", "Pro aktif. Kabar WA ke owner masuk antrean.");

        let shop = shop_row(&fx).await?;
        assert_eq!(shop.plan, Plan::Pro, "{slug}");
        assert_eq!(shop.pro_period, Some(period), "{slug}");
        assert_eq!(shop.pro_until, Some(ts(expected)), "{slug}");
        let paid = SubscriptionPayment::find_or_fail(inv.id).await?;
        assert_eq!(paid.status, InvoiceStatus::Aktif);
        assert_eq!(paid.verified_by, Some(admin.id));
        app.assert_database_has(
            "wa_messages",
            json!({
                "shop_id": fx.shop.id,
                "to_phone": "6281200009999",
                "kind": "owner_notice",
                "body": format!("Langganan Pro untuk Fase Lima Clean sudah aktif sampai {label}."),
            }),
        )
        .await;

        // A second click a day later changes nothing: the invoice is no longer waiting.
        app.travel_to(ts("2026-11-30T05:00:00Z"));
        app.post(format!("{ADMIN}/tagihan/{}/aktifkan", inv.id))
            .acting_as(&admin)
            .await
            .assert_redirect_to("/tagihan")
            .assert_session_has("error", "Tagihan ini tidak sedang menunggu verifikasi.");
        assert_eq!(
            shop_row(&fx).await?.pro_until,
            Some(ts(expected)),
            "{slug} double click"
        );
        fx.shop = shop;
    }
    let logs = admin_logs("admin.invoice_activate").await?;
    assert_eq!(logs.len(), 5);
    assert!(
        logs.iter()
            .all(|l| l.actor_user_id == Some(admin.id) && l.shop_id.is_some())
    );
    Ok(())
}

#[laravel::test(app = admin_app)]
async fn only_invoices_under_review_can_be_approved_and_rejection_needs_a_reason(
    app: Application,
) -> laravel::Result<()> {
    let admin = admin_user().await?;
    let fx = shop_fixture("sa-tolak", "SAT", Plan::Gratis).await?;
    for status in [
        InvoiceStatus::MenungguBayar,
        InvoiceStatus::Ditolak,
        InvoiceStatus::Kedaluwarsa,
    ] {
        let inv = pending_invoice(&fx, ProPeriod::Bulanan, status).await?;
        app.post(format!("{ADMIN}/tagihan/{}/aktifkan", inv.id))
            .acting_as(&admin)
            .await
            .assert_session_has("error", "Tagihan ini tidak sedang menunggu verifikasi.");
        assert_eq!(SubscriptionPayment::find_or_fail(inv.id).await?.status, status);
    }
    assert_eq!(shop_row(&fx).await?.plan, Plan::Gratis);

    let inv = pending_invoice(&fx, ProPeriod::Bulanan, InvoiceStatus::MenungguVerifikasi).await?;
    app.post(format!("{ADMIN}/tagihan/{}/tolak", inv.id))
        .acting_as(&admin)
        .from(&format!("{ADMIN}/tagihan"))
        .form([("_form", format!("reject-{}", inv.id).as_str()), ("reason", " ")])
        .await
        .assert_invalid_in(&format!("reject-{}", inv.id), &["reason"]);
    app.post(format!("{ADMIN}/tagihan/{}/tolak", inv.id))
        .acting_as(&admin)
        .form([("reason", "Nominal mutasi tidak cocok")])
        .await
        .assert_redirect_to("/tagihan");
    let row = SubscriptionPayment::find_or_fail(inv.id).await?;
    assert_eq!(row.status, InvoiceStatus::Ditolak);
    assert_eq!(row.reject_reason.as_deref(), Some("Nominal mutasi tidak cocok"));
    assert_eq!(shop_row(&fx).await?.plan, Plan::Gratis);
    // Rejecting twice is refused too.
    app.post(format!("{ADMIN}/tagihan/{}/tolak", inv.id))
        .acting_as(&admin)
        .form([("reason", "Lagi")])
        .await
        .assert_session_has("error", "Tagihan ini tidak sedang menunggu verifikasi.");
    assert_eq!(admin_logs("admin.invoice_reject").await?.len(), 1);

    // The owner sees the reason on the billing page.
    app.get("/langganan")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_ok()
        .assert_see("Nominal mutasi tidak cocok");
    Ok(())
}

#[laravel::test(app = admin_app)]
async fn manual_pro_changes_need_a_reason_and_revoking_keeps_the_date(app: Application) -> laravel::Result<()> {
    let admin = admin_user().await?;
    let fx = shop_fixture("sa-manual", "SAM", Plan::Gratis).await?;
    let url = format!("{ADMIN}/toko/{}/paket", fx.shop.id);
    app.travel_to(ts("2026-11-29T05:00:00Z"));

    app.post(&url)
        .acting_as(&admin)
        .from(&format!("{ADMIN}/toko/{}", fx.shop.id))
        .form([("_form", "plan"), ("change", "perpanjang_bulan"), ("reason", "")])
        .await
        .assert_invalid_in("plan", &["reason"]);
    app.post(&url)
        .acting_as(&admin)
        .from(&format!("{ADMIN}/toko/{}", fx.shop.id))
        .form([("_form", "plan"), ("change", "selamanya"), ("reason", "Promo pilot")])
        .await
        .assert_invalid_in("plan", &["change"]);
    assert_eq!(shop_row(&fx).await?.plan, Plan::Gratis);

    app.post(&url)
        .acting_as(&admin)
        .form([("change", "perpanjang_bulan"), ("reason", "Promo pilot")])
        .await
        .assert_redirect_to(format!("/toko/{}", fx.shop.id));
    let shop = shop_row(&fx).await?;
    assert_eq!((shop.plan, shop.pro_period), (Plan::Pro, Some(ProPeriod::Bulanan)));
    assert_eq!(shop.pro_until, Some(ts("2026-12-29T05:00:00Z")));

    app.post(&url)
        .acting_as(&admin)
        .form([("change", "perpanjang_tahun"), ("reason", "Kompensasi gangguan")])
        .await
        .assert_redirect();
    assert_eq!(shop_row(&fx).await?.pro_until, Some(ts("2027-12-29T05:00:00Z")));

    app.travel_to(ts("2026-12-05T00:00:00Z"));
    app.post(&url)
        .acting_as(&admin)
        .form([("change", "nonaktifkan"), ("reason", "Toko minta berhenti")])
        .await
        .assert_redirect();
    let shop = shop_row(&fx).await?;
    assert_eq!(shop.plan, Plan::Gratis);
    assert_eq!(shop.pro_until, Some(ts("2026-12-05T00:00:00Z")));

    let reasons: Vec<String> = admin_logs("admin.pro_manual")
        .await?
        .iter()
        .filter_map(|l| l.meta.as_ref()?.get("reason")?.as_str().map(str::to_owned))
        .collect();
    assert_eq!(reasons, ["Promo pilot", "Kompensasi gangguan", "Toko minta berhenti"]);
    Ok(())
}

#[laravel::test(app = admin_app)]
async fn suspending_closes_the_shop_for_owner_staff_and_customers_but_not_tracking(
    app: Application,
) -> laravel::Result<()> {
    let admin = admin_user().await?;
    let fx = shop_fixture("sa-suspend", "SAS", Plan::Pro).await?;
    let (order, _) = support::order_with_pairs(
        &fx,
        &fx.branch,
        "SAS-7Q4M2X",
        app::support::order_status::OrderStatus::Diterima,
        1,
    )
    .await?;
    let host = shop_host(&fx.shop);

    app.post(format!("{ADMIN}/toko/{}/tangguhkan", fx.shop.id))
        .acting_as(&admin)
        .from(&format!("{ADMIN}/toko/{}", fx.shop.id))
        .form([("_form", "suspend"), ("reason", "")])
        .await
        .assert_invalid_in("suspend", &["reason"]);
    assert!(!shop_row(&fx).await?.is_suspended());

    app.post(format!("{ADMIN}/toko/{}/tangguhkan", fx.shop.id))
        .acting_as(&admin)
        .form([("reason", "Laporan penipuan")])
        .await
        .assert_redirect_to(format!("/toko/{}", fx.shop.id));
    let shop = shop_row(&fx).await?;
    assert_eq!(shop.suspend_reason.as_deref(), Some("Laporan penipuan"));

    for user in [&fx.owner, &fx.staff] {
        app.get("/order")
            .header("host", APP_HOST)
            .acting_as(user)
            .await
            .assert_redirect_to("/ditangguhkan");
    }
    app.get("/pengaturan")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_redirect_to("/ditangguhkan");
    // No way around it through the new-shop wizard either.
    for user in [&fx.owner, &fx.staff] {
        app.get("/")
            .header("host", APP_HOST)
            .acting_as(user)
            .await
            .assert_redirect_to("/ditangguhkan");
        app.get("/mulai")
            .header("host", APP_HOST)
            .acting_as(user)
            .await
            .assert_redirect_to("/ditangguhkan");
        app.get("/ditangguhkan")
            .header("host", APP_HOST)
            .acting_as(user)
            .await
            .assert_ok()
            .assert_see("Toko sedang ditangguhkan");
    }
    app.post("/mulai")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form([
            ("name", "Toko Pengganti"),
            ("slug", "toko-pengganti"),
            ("accent_color", "#16423c"),
            ("branch_name", "Cabang Utama"),
            ("whatsapp", "081234567890"),
        ])
        .await
        .assert_forbidden();
    assert!(Shop::first_where(Shop::slug.eq("toko-pengganti")).await?.is_none());
    app.get(format!("http://{host}/")).await.assert_not_found();
    app.get(format!("http://{host}/pesan")).await.assert_not_found();
    app.get(format!("http://{host}/t/{}", order.track_token))
        .await
        .assert_ok();
    app.get(format!("{ADMIN}/"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_see("Ditangguhkan");

    app.post(format!("{ADMIN}/toko/{}/aktifkan", fx.shop.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to(format!("/toko/{}", fx.shop.id));
    assert!(!shop_row(&fx).await?.is_suspended());
    app.get("/order")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_ok();
    app.get(format!("http://{host}/")).await.assert_ok();

    app.get("/riwayat")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_ok()
        .assert_see("Toko ditangguhkan oleh Bebasuhan")
        .assert_see("Alasan: Laporan penipuan")
        .assert_see("Toko diaktifkan lagi oleh Bebasuhan")
        .assert_dont_see("admin.shop_suspend");
    assert_eq!(admin_logs("admin.shop_suspend").await?.len(), 1);
    assert_eq!(admin_logs("admin.shop_unsuspend").await?.len(), 1);
    app.get(format!("{ADMIN}/audit"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_see("Tangguhkan toko · Fase Lima Clean")
        .assert_see("Alasan: Laporan penipuan")
        .assert_see("Aktifkan toko lagi · Fase Lima Clean");
    Ok(())
}

fn proof_png() -> Vec<u8> {
    let img = RgbImage::from_pixel(240, 240, image::Rgb([220, 224, 222]));
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, ImageFormat::Png).expect("encode png");
    out.into_inner()
}

#[laravel::test(app = admin_app)]
async fn the_admin_sees_billing_proofs_from_the_emailed_queue_link(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(UPLOADS_DISK)?;
    let _mail = mail::fake();
    let admin = admin_user().await?;
    let fx = shop_fixture("sa-bukti", "SAB", Plan::Gratis).await?;
    let other = shop_fixture("sa-bukti-lain", "SAL", Plan::Gratis).await?;

    app.post("/langganan/tagihan")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form([("period", "bulanan"), ("branch_count", "1")])
        .await
        .assert_redirect();
    let inv = SubscriptionPayment::query()
        .filter(SubscriptionPayment::shop_id.eq(fx.shop.id))
        .first_or_fail()
        .await?;
    app.post(format!("/langganan/tagihan/{}/bukti", inv.id))
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .attach("proof", Attachment::from_data(proof_png(), "bukti.png"))
        .await
        .assert_redirect_to("/langganan");
    let key = SubscriptionPayment::find_or_fail(inv.id)
        .await?
        .proof_path
        .expect("proof");

    app.get(format!("{ADMIN}/tagihan"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_view_is("admin.invoices")
        .assert_see(&inv.number)
        .assert_see(&format!("/files/{key}"));
    app.get(format!("{ADMIN}/files/{key}"))
        .acting_as(&admin)
        .await
        .assert_ok();
    app.get(format!("/files/{key}"))
        .header("host", APP_HOST)
        .acting_as(&other.owner)
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test(app = admin_app)]
async fn wa_panel_shows_device_health_masked_webhooks_and_audits_platform_changes(
    app: Application,
) -> laravel::Result<()> {
    let admin = admin_user().await?;
    let mut settings = PlatformSetting::singleton().await?;
    update!(settings {
        wa_device_status: "disconnect"
    })
    .await?;
    create!(WebhookLog {
        provider: "fonnte",
        event_id: "fonnte:panel-1",
        payload: json!({ "sender": "6281234567890", "message": "cek SKL-7Q4M2X" }),
        status: "processed",
        created_at: laravel::now(),
    })
    .await?;

    app.get(format!("{ADMIN}/wa"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_see("Putus")
        .assert_see("0812****7890")
        .assert_see("cek SKL-7Q4M2X")
        .assert_dont_see("6281234567890");
    assert_eq!(mask_phone(Some("6281234567890")), "0812****7890");
    assert_eq!(mask_phone(None), "-");

    for slot in ["backup", "primary"] {
        app.post(format!("{ADMIN}/wa/nomor"))
            .acting_as(&admin)
            .form([("slot", slot)])
            .await
            .assert_redirect_to("/wa");
    }
    assert_eq!(PlatformSetting::singleton().await?.active_wa_slot, WaSlot::Primary);
    app.post(format!("{ADMIN}/wa/nomor"))
        .acting_as(&admin)
        .form([("slot", "ketiga")])
        .await
        .assert_session_has("error", "Pilih nomor utama atau cadangan.");
    app.post(format!("{ADMIN}/wa/batas"))
        .acting_as(&admin)
        .from(&format!("{ADMIN}/wa"))
        .form([("_form", "limits"), ("hourly", "50"), ("daily", "10")])
        .await
        .assert_invalid_in("limits", &["daily"]);
    app.post(format!("{ADMIN}/wa/batas"))
        .acting_as(&admin)
        .form([("hourly", "40"), ("daily", "300")])
        .await
        .assert_redirect_to("/wa");
    let s = PlatformSetting::singleton().await?;
    assert_eq!((s.hourly_limit, s.daily_limit), (40, 300));

    let platform: Vec<String> = AuditLog::query()
        .filter(AuditLog::shop_id.is_null() & AuditLog::actor_user_id.eq(admin.id))
        .order_by(AuditLog::id.asc())
        .get()
        .await?
        .into_iter()
        .map(|l| l.action)
        .collect();
    assert_eq!(platform, ["admin.wa_switch", "admin.wa_switch", "admin.wa_limits"]);
    app.get(format!("{ADMIN}/audit"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_see("Ubah batas kirim WA · Platform");
    Ok(())
}

#[laravel::test(app = admin_app)]
async fn owners_request_standees_and_the_admin_works_the_queue(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let admin = admin_user().await?;
    let mut fx = shop_fixture("sa-standee", "SAD", Plan::Pro).await?;
    let other = shop_fixture("sa-standee-lain", "SAE", Plan::Gratis).await?;
    app.travel_to(ts("2026-11-29T05:00:00Z"));
    update!(fx.shop {
        pro_period: Some(ProPeriod::Tahunan),
        pro_until: Some(ts("2027-06-01T00:00:00Z")),
    })
    .await?;
    let form = |qty: &'static str| {
        [
            ("branch_id", fx.branch.id.to_string()),
            ("quantity", qty.to_owned()),
            ("recipient_name", "Rani Owner".to_owned()),
            ("phone", "0812 3456 7890".to_owned()),
            ("address", "Jl. Ahmad Yani Km 5 No. 12, Banjarmasin 70249".to_owned()),
        ]
    };

    app.get("/ulasan/standee")
        .header("host", APP_HOST)
        .acting_as(&fx.staff)
        .await
        .assert_redirect_to("/");
    app.post("/ulasan/standee")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .from("/ulasan/standee")
        .form([("branch_id", fx.branch.id.to_string()), ("quantity", "0".to_owned())])
        .await
        .assert_invalid_messages(&[("quantity", "Jumlah standee 1 sampai 20.")]);
    // Another shop's branch is refused.
    app.post("/ulasan/standee")
        .header("host", APP_HOST)
        .acting_as(&other.owner)
        .from("/ulasan/standee")
        .form(form("1"))
        .await
        .assert_invalid_messages(&[("branch_id", "Cabang tidak ditemukan.")]);

    // Yearly Pro: the first standee of the branch is free, the next one is not.
    for qty in ["3", "1"] {
        app.post("/ulasan/standee")
            .header("host", APP_HOST)
            .acting_as(&fx.owner)
            .form(form(qty))
            .await
            .assert_redirect_to("/ulasan/standee");
    }
    let rows = StandeeRequest::query()
        .filter(StandeeRequest::shop_id.eq(fx.shop.id))
        .order_by(StandeeRequest::id.asc())
        .get()
        .await?;
    assert_eq!(
        rows.iter().map(|r| (r.quantity, r.free_quantity)).collect::<Vec<_>>(),
        [(3, 1), (1, 0)]
    );
    assert_eq!(rows[0].phone, "6281234567890");
    app.assert_database_has(
        "wa_messages",
        json!({
            "to_phone": "6281200001111",
            "kind": "system_alert",
            "body": "[Bebasuhan] Permintaan standee dari Fase Lima Clean (Pusat): 3 buah, 1 gratis (Pro tahunan). Cek panel admin.",
        }),
    )
    .await;
    mail.assert_sent_times::<StandeeRequestAlertMail>(2);
    mail.assert_sent_where::<StandeeRequestAlertMail>(|sent| {
        sent.has_to("admin@bebasuhan.com") && sent.mailable().admin_url == "http://admin.localhost:8000/standee"
    });
    assert!(
        StandeeRequest::query()
            .filter(StandeeRequest::shop_id.eq(other.shop.id))
            .get()
            .await?
            .is_empty()
    );

    app.get(format!("{ADMIN}/standee"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_see("Baru · 3 standee")
        .assert_see("(1 gratis, Pro tahunan)");
    app.post(format!("{ADMIN}/standee/{}", rows[0].id))
        .acting_as(&admin)
        .form([("status", "dikirim"), ("note", "Resi JNE 123")])
        .await
        .assert_redirect_to("/standee");
    let sent = StandeeRequest::find_or_fail(rows[0].id).await?;
    assert_eq!(sent.status, StandeeStatus::Dikirim);
    assert_eq!(sent.admin_note.as_deref(), Some("Resi JNE 123"));
    app.post(format!("{ADMIN}/standee/{}", rows[0].id))
        .acting_as(&admin)
        .from(&format!("{ADMIN}/standee"))
        .form([("status", "hilang")])
        .await
        .assert_redirect_back_with_errors(&["status"]);
    assert_eq!(admin_logs("admin.standee_status").await?.len(), 1);

    app.get("/ulasan/standee")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_ok()
        .assert_see("Sudah dikirim")
        .assert_see("Resi JNE 123");
    app.get("/ulasan/standee")
        .header("host", APP_HOST)
        .acting_as(&other.owner)
        .await
        .assert_ok()
        .assert_dont_see("Resi JNE 123");
    fx.shop = shop_row(&fx).await?;
    Ok(())
}

#[laravel::test(app = admin_app)]
async fn official_wa_templates_are_validated_audited_and_used_for_automated_notices(
    app: Application,
) -> laravel::Result<()> {
    let admin = admin_user().await?;
    app.get(format!("{ADMIN}/wa"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_see("Template resmi WA Otomatis")
        .assert_see("Pengingat belum diambil")
        .assert_see("{hari_siap}");

    for bad in [
        "Halo {nama}, sepatu kamu sudah kami terima.",
        "Order {kode} cek di https://contoh.id ya",
    ] {
        app.post(format!("{ADMIN}/wa/template"))
            .acting_as(&admin)
            .from(&format!("{ADMIN}/wa"))
            .form([("_form", "templates"), ("tpl_diterima", bad)])
            .await
            .assert_invalid_in("templates", &["tpl_diterima"]);
    }
    assert_eq!(PlatformWaTemplate::query().count().await?, 0);

    let custom = "Halo {nama}, order {kode} di {toko} kami terima.\nBalas STOP untuk berhenti.";
    app.post(format!("{ADMIN}/wa/template"))
        .acting_as(&admin)
        .form([("tpl_diterima", custom), ("tpl_lunas", "")])
        .await
        .assert_redirect_to("/wa");
    assert_eq!(
        PlatformWaTemplate::template_for("diterima").await?.as_deref(),
        Some("Halo {nama}, order {kode} di {toko} kami terima.")
    );
    assert_eq!(PlatformWaTemplate::template_for("pickup_reminder").await?, None);
    assert_eq!(PlatformWaTemplate::query().count().await?, 6);
    let logs = admin_logs("admin.wa_templates").await?;
    assert_eq!(logs.len(), 1);
    assert_eq!(
        logs[0].meta.as_ref().unwrap()["customizedEvents"],
        serde_json::json!(["diterima"])
    );
    app.get(format!("{ADMIN}/audit"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_see("Ubah template WA resmi");

    let fx = shop_fixture("tpl-resmi", "TPR", Plan::Pro).await?;
    let (order, _) = order_with_pairs(&fx, &fx.branch, "TPR-AAAAA1", OrderStatus::Diterima, 1).await?;
    let customer = Customer::find_or_fail(order.customer_id).await?;
    create!(WaOptin {
        shop: &fx.shop,
        phone: &customer.phone,
        status: WaOptinStatus::Aktif,
        source_order_id: Some(order.id),
        updated_at: laravel::now(),
    })
    .await?;
    let sent = enqueue_customer_order_notice(fx.shop.id, order.id, CustomerNoticeEvent::Diterima)
        .await?
        .expect("queued");
    assert!(sent.body.contains("order TPR-AAAAA1 di Fase Lima Clean kami terima."));
    assert!(sent.body.ends_with("\nBalas STOP untuk berhenti."));
    assert_eq!(sent.body.matches("Balas STOP").count(), 1);

    let lunas = enqueue_customer_order_notice(fx.shop.id, order.id, CustomerNoticeEvent::Lunas)
        .await?
        .expect("queued");
    assert!(
        lunas.body.contains("sudah lunas."),
        "default text stays for events without an override"
    );
    Ok(())
}
