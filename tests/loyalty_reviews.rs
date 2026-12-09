mod support;

use app::actions::loyalty::award_stamps_for_order;
use app::models::{AuditLog, LoyaltyProgram, LoyaltyStamp, Order, PayStatus, Plan, Review, Voucher};
use app::support::order_status::OrderStatus;
use laravel::model::update;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use support::{APP_HOST, ShopFixture, order_with_pairs, shop_fixture, shop_host};

const PLACE_ID: &str = "ChIJN1t_tDeuEmsRUsoyG83frY4";

fn loyalty_form(after_full: &str) -> Vec<(&'static str, String)> {
    vec![
        ("active", "on".into()),
        ("mode", "per_pasang".into()),
        ("target_stamps", "4".into()),
        ("after_full_mode", after_full.into()),
        ("valid_days", "30".into()),
        ("card_title", "Kartu Setia".into()),
        ("card_bg_color", "#173558".into()),
        ("card_accent_color", "#ea580c".into()),
        ("card_columns", "4".into()),
        ("stamp_icon", "check".into()),
        ("milestones[0][stamp_number]", "2".into()),
        ("milestones[0][badge_text]", "10%".into()),
        ("milestones[0][reward_type]", "persen".into()),
        ("milestones[0][reward_value]", "10".into()),
        ("milestones[0][reward_label]", "Diskon 10%".into()),
        ("milestones[1][stamp_number]", "4".into()),
        ("milestones[1][badge_text]", "GRATIS".into()),
        ("milestones[1][reward_type]", "nominal".into()),
        ("milestones[1][reward_value]", "50000".into()),
        ("milestones[1][reward_label]", "Potongan Rp50.000".into()),
    ]
}

async fn finish_paid(order: &mut Order) -> laravel::Result<()> {
    let now: Timestamp = laravel::now().into();
    update!(order {
        status: OrderStatus::Selesai,
        pay_status: PayStatus::Lunas,
        paid_at: Some(now),
        completed_at: Some(now)
    })
    .await?;
    Ok(())
}

#[laravel::test]
async fn stamp_card_issues_a_voucher_per_milestone(app: Application) -> laravel::Result<()> {
    let fx = shop_fixture("loy-multi", "LOY", Plan::Pro).await?;

    // Active without any milestone is refused.
    app.post("/loyalti")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form(
            loyalty_form("auto_reset_carry")
                .into_iter()
                .filter(|(k, _)| !k.starts_with("milestones"))
                .collect::<Vec<_>>(),
        )
        .await
        .assert_status(422)
        .assert_see("Tambahkan minimal 1 hadiah di kartu sebelum mengaktifkan program stempel.");
    let mut bad = loyalty_form("auto_reset_carry");
    bad[2].1 = "31".into();
    app.post("/loyalti")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form(bad)
        .await
        .assert_status(422)
        .assert_see("Isi 2 sampai 30 slot stempel.");
    app.post("/loyalti")
        .header("host", APP_HOST)
        .acting_as(&fx.staff)
        .form(loyalty_form("auto_reset_carry"))
        .await
        .assert_status(403);

    app.post("/loyalti")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form(loyalty_form("auto_reset_carry"))
        .await
        .assert_redirect_to("/loyalti");
    let program = LoyaltyProgram::query()
        .filter(LoyaltyProgram::shop_id.eq(fx.shop.id))
        .first_or_fail()
        .await?;
    assert_eq!((program.target_stamps, program.card_title.as_str()), (4, "Kartu Setia"));

    // Live preview renders the same card on the server.
    app.post("/loyalti/pratinjau")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form(
            loyalty_form("auto_reset_carry")
                .into_iter()
                .chain([("preview_stamps", "3".to_owned())])
                .collect::<Vec<_>>(),
        )
        .await
        .assert_ok()
        .assert_see("Kartu Setia");

    // 5 pairs on a 4-slot carry card: hits slot 2 and 4, one stamp carries over.
    let (mut order, _) = order_with_pairs(&fx, &fx.branch, "LOY-AAAAA1", OrderStatus::Dicuci, 5).await?;
    finish_paid(&mut order).await?;
    let issued = award_stamps_for_order(fx.shop.id, order.id).await?.unwrap_or_default();
    assert_eq!(issued.len(), 2);
    assert_eq!(
        award_stamps_for_order(fx.shop.id, order.id)
            .await?
            .unwrap_or_default()
            .len(),
        0,
        "no double award"
    );
    let rewards = Voucher::query()
        .filter(Voucher::shop_id.eq(fx.shop.id) & Voucher::customer_id.eq(order.customer_id))
        .get()
        .await?;
    assert_eq!(rewards.len(), 2);
    let balance: i32 = LoyaltyStamp::query()
        .filter(LoyaltyStamp::customer_id.eq(order.customer_id))
        .get()
        .await?
        .iter()
        .map(|s| s.stamps_delta)
        .sum();
    assert_eq!(balance, 1);

    // Card is on the tracking page and the storefront promo.
    app.get(format!("/t/{}", order.track_token))
        .header("host", shop_host(&fx.shop))
        .await
        .assert_ok()
        .assert_see("Kartu Setia");
    app.get("/")
        .header("host", shop_host(&fx.shop))
        .await
        .assert_ok()
        .assert_see("Contoh kartu pelanggan");

    // Unused reward vouchers are listed on the customer page with a prefilled WA link.
    let code = &rewards.iter().find(|v| v.value == 10).expect("10% reward").code;
    app.get(format!("/pelanggan/{}", order.customer_id))
        .header("host", APP_HOST)
        .acting_as(&fx.staff)
        .await
        .assert_ok()
        .assert_see("Voucher hadiah belum dipakai")
        .assert_see(code)
        .assert_see(&format!("Kode%20voucher%3A%20%2A{code}%2A"));

    // The owner's "Hadiah voucher" template replaces the default text.
    app.post("/template-wa")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form([("tpl_hadiah_voucher", "Bonus {hadiah} pakai {kode_voucher}")])
        .await
        .assert_redirect_to("/template-wa");
    app.get("/template-wa")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_ok()
        .assert_see("Hadiah voucher")
        .assert_see("Bonus {hadiah} pakai {kode_voucher}");
    app.get(format!("/pelanggan/{}", order.customer_id))
        .header("host", APP_HOST)
        .acting_as(&fx.staff)
        .await
        .assert_ok()
        .assert_see(&format!("text=Bonus%20Diskon%2010%25%20pakai%20{code}"));

    // Staff can reset a card; another tenant cannot.
    let other = shop_fixture("loy-multi-b", "LOB", Plan::Pro).await?;
    app.post(format!("/pelanggan/{}/stempel/hapus", order.customer_id))
        .header("host", APP_HOST)
        .acting_as(&other.staff)
        .await
        .assert_not_found();
    app.post(format!("/pelanggan/{}/stempel/hapus", order.customer_id))
        .header("host", APP_HOST)
        .acting_as(&fx.staff)
        .await
        .assert_redirect();
    Ok(())
}

async fn balance_after(
    fx: &ShopFixture,
    code: &str,
    mode: &str,
    pairs: i32,
    app: &Application,
) -> laravel::Result<(i32, usize)> {
    app.post("/loyalti")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form(loyalty_form(mode))
        .await
        .assert_redirect();
    let (mut order, _) = order_with_pairs(fx, &fx.branch, code, OrderStatus::Dicuci, pairs).await?;
    finish_paid(&mut order).await?;
    let issued = award_stamps_for_order(fx.shop.id, order.id)
        .await?
        .unwrap_or_default()
        .len();
    let balance = LoyaltyStamp::query()
        .filter(LoyaltyStamp::customer_id.eq(order.customer_id))
        .get()
        .await?
        .iter()
        .map(|s| s.stamps_delta)
        .sum();
    Ok((balance, issued))
}

#[laravel::test]
async fn reset_modes_drop_or_hold_extra_stamps(app: Application) -> laravel::Result<()> {
    let fx = shop_fixture("loy-modes", "LMD", Plan::Pro).await?;
    assert_eq!(balance_after(&fx, "LMD-AAAAA1", "auto_reset", 6, &app).await?, (0, 2));
    assert_eq!(balance_after(&fx, "LMD-AAAAA2", "stop", 6, &app).await?, (4, 2));
    assert_eq!(
        balance_after(&fx, "LMD-AAAAA3", "auto_reset_carry", 6, &app).await?,
        (2, 3)
    );

    // Free shops never earn stamps.
    let free = shop_fixture("loy-free", "LFR", Plan::Gratis).await?;
    let (mut order, _) = order_with_pairs(&free, &free.branch, "LFR-AAAAA1", OrderStatus::Dicuci, 2).await?;
    finish_paid(&mut order).await?;
    assert!(
        award_stamps_for_order(free.shop.id, order.id)
            .await?
            .unwrap_or_default()
            .is_empty()
    );
    Ok(())
}

#[laravel::test]
async fn one_star_review_still_shows_google_button_and_is_one_per_order(app: Application) -> laravel::Result<()> {
    let fx = shop_fixture("rev-one", "REV", Plan::Gratis).await?;
    let mut shop = fx.shop.clone();
    update!(shop {
        google_place_id: Some(PLACE_ID.to_owned())
    })
    .await?;
    let host = shop_host(&shop);
    let (order, _) = order_with_pairs(&fx, &fx.branch, "REV-AAAAA1", OrderStatus::Selesai, 1).await?;
    let (open, _) = order_with_pairs(&fx, &fx.branch, "REV-AAAAA2", OrderStatus::Dicuci, 1).await?;
    let url = format!("/t/{}/ulasan", order.track_token);

    app.get(format!("/t/{}", open.track_token))
        .header("host", &host)
        .await
        .assert_ok()
        .assert_dont_see("Kirim ulasan");
    app.post(format!("/t/{}/ulasan", open.track_token))
        .header("host", &host)
        .form([("rating", "5")])
        .await
        .assert_invalid(&["rating"]);

    app.post(&url)
        .header("host", &host)
        .form([("rating", "1"), ("comment", "Kurang bersih")])
        .await
        .assert_redirect_to(format!("/t/{}#ulasan", order.track_token));
    app.get(format!("/t/{}", order.track_token))
        .header("host", &host)
        .await
        .assert_ok()
        .assert_see("Ulas di Google Maps")
        .assert_see(PLACE_ID)
        .assert_see("Terima kasih atas ulasanmu");
    // Never editable: a second post is refused and the first stays.
    app.post(&url)
        .header("host", &host)
        .form([("rating", "5")])
        .await
        .assert_invalid(&["rating"]);
    let reviews = Review::query().filter(Review::order_id.eq(order.id)).get().await?;
    assert_eq!((reviews.len(), reviews[0].rating), (1, 1));

    // Owner hides it; staff and other tenants cannot.
    let id = reviews[0].id;
    app.post(format!("/ulasan/{id}/tampil"))
        .header("host", APP_HOST)
        .acting_as(&fx.staff)
        .form([("hidden", "on")])
        .await
        .assert_status(403);
    let other = shop_fixture("rev-one-b", "REB", Plan::Pro).await?;
    app.post(format!("/ulasan/{id}/tampil"))
        .header("host", APP_HOST)
        .acting_as(&other.owner)
        .form([("hidden", "on")])
        .await
        .assert_not_found();
    app.post(format!("/ulasan/{id}/tampil"))
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .form([("hidden", "on")])
        .await
        .assert_redirect();
    assert!(Review::find_or_fail(id).await?.hidden);
    assert!(
        AuditLog::query()
            .filter(AuditLog::shop_id.eq(fx.shop.id) & AuditLog::action.eq("review.hide"))
            .first()
            .await?
            .is_some()
    );
    app.get("/ulasan")
        .header("host", APP_HOST)
        .acting_as(&other.owner)
        .await
        .assert_dont_see("Kurang bersih");
    Ok(())
}

#[laravel::test]
async fn review_posts_are_rate_limited_per_order(app: Application) -> laravel::Result<()> {
    let fx = shop_fixture("rev-rate", "RRT", Plan::Gratis).await?;
    let host = shop_host(&fx.shop);
    let (order, _) = order_with_pairs(&fx, &fx.branch, "RRT-AAAAA1", OrderStatus::Selesai, 1).await?;
    let url = format!("/t/{}/ulasan", order.track_token);
    for _ in 0..3 {
        app.post(&url)
            .header("host", &host)
            .form([("rating", "9")])
            .await
            .assert_invalid(&["rating"]);
    }
    // 4th try in 10 minutes is blocked even with a valid rating.
    app.post(&url)
        .header("host", &host)
        .form([("rating", "5")])
        .await
        .assert_invalid(&["rating"]);
    assert!(
        Review::query()
            .filter(Review::order_id.eq(order.id))
            .first()
            .await?
            .is_none()
    );
    Ok(())
}

#[laravel::test]
async fn review_qr_exports_png_and_pdf(app: Application) -> laravel::Result<()> {
    let fx = shop_fixture("rev-qr", "RQR", Plan::Gratis).await?;
    app.get("/ulasan/qr?format=png")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_status(400);
    let mut shop = fx.shop.clone();
    update!(shop {
        google_place_id: Some(PLACE_ID.to_owned())
    })
    .await?;
    app.get("/ulasan/qr?format=png")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_ok()
        .assert_header("content-type", "image/png")
        .assert_see("PNG");
    for f in ["pdf-a5", "pdf-a6"] {
        app.get(format!("/ulasan/qr?format={f}"))
            .header("host", APP_HOST)
            .acting_as(&fx.owner)
            .await
            .assert_ok()
            .assert_header("content-type", "application/pdf")
            .assert_header_contains("content-disposition", f)
            .assert_see("%PDF-");
    }
    app.get("/ulasan/qr?format=gif")
        .header("host", APP_HOST)
        .acting_as(&fx.owner)
        .await
        .assert_status(400);
    app.get("/ulasan/qr?format=png")
        .header("host", APP_HOST)
        .acting_as(&fx.staff)
        .await
        .assert_status(403);
    Ok(())
}
