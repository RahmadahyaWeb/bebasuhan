use std::io::Cursor;

use app::models::{Shop, User};
use app::services::maps::{
    google_review_url, is_maps_url, is_place_id, place_id_from_feature_id, place_id_from_url, resolve_place_id,
};
use app::services::qris::{check_static_qris, crc16, decode_qr_image};
use app::support::owner_wa::{new_owner_code, owner_opt_in_link};
use image::{GrayImage, ImageFormat, Luma};
use laravel::http::client::{self, Attachment};
use laravel::testing::prelude::*;
use qrcode::QrCode;

fn tlv(tag: &str, value: &str) -> String {
    format!("{tag}{:02}{value}", value.len())
}

fn make_qris(body_without_crc: &str) -> String {
    let payload = format!("{body_without_crc}6304");
    format!("{payload}{}", crc16(&payload))
}

fn encode_qr_png(content: &str) -> Vec<u8> {
    let code = QrCode::new(content.as_bytes()).expect("QR encode should succeed");
    let width = code.width();
    let quiet = 4_usize;
    let scale = 6_usize;
    let side = ((width + quiet * 2) * scale) as u32;
    let mut img = GrayImage::from_pixel(side, side, Luma([255]));

    for y in 0..width {
        for x in 0..width {
            if code[(x, y)] == qrcode::Color::Dark {
                for dy in 0..scale {
                    for dx in 0..scale {
                        let px = ((x + quiet) * scale + dx) as u32;
                        let py = ((y + quiet) * scale + dy) as u32;
                        img.put_pixel(px, py, Luma([0]));
                    }
                }
            }
        }
    }

    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, ImageFormat::Png)
        .expect("PNG encode should succeed");
    out.into_inner()
}

#[test]
fn qris_crc16_and_validation_rules() {
    assert_eq!(crc16("123456789"), "29B1");

    let merchant_account = format!(
        "{}{}{}{}",
        tlv("00", "ID.CO.BRI.WWW"),
        tlv("01", "936000020000000000"),
        tlv("02", "ABC1234567"),
        tlv("03", "UME"),
    );
    let valid = make_qris(&format!(
        "{}{}{}{}{}{}{}{}",
        tlv("00", "01"),
        tlv("01", "11"),
        tlv("26", &merchant_account),
        tlv("52", "5499"),
        tlv("53", "360"),
        tlv("58", "ID"),
        tlv("59", "SOKLENN CARE"),
        tlv("60", "BALIKPAPAN"),
    ));
    let parsed = check_static_qris(&valid).expect("valid static QRIS should pass");
    assert_eq!(parsed.merchant_name, "SOKLENN CARE");
    assert_eq!(parsed.merchant_city, "BALIKPAPAN");

    // Dynamic QRIS (01=12) is rejected
    let dynamic = make_qris(&format!(
        "{}{}{}{}{}{}",
        tlv("00", "01"),
        tlv("01", "12"),
        tlv("53", "360"),
        tlv("58", "ID"),
        tlv("59", "SOKLENN CARE"),
        tlv("60", "BALIKPAPAN"),
    ));
    let err = check_static_qris(&dynamic).unwrap_err();
    assert!(err.contains("dinamis"), "unexpected error: {err}");

    // Bad CRC rejected
    let bad_crc = format!("{}0000", &valid[..valid.len() - 4]);
    assert!(check_static_qris(&bad_crc).is_err());

    // Non-ID QRIS rejected
    let foreign = make_qris(&format!(
        "{}{}{}{}{}{}",
        tlv("00", "01"),
        tlv("01", "11"),
        tlv("53", "840"),
        tlv("58", "US"),
        tlv("59", "ACME STORE"),
        tlv("60", "NEW YORK"),
    ));
    assert!(check_static_qris(&foreign).is_err());
}

#[test]
fn qris_image_decodes_soklenn_jpeg_and_generated_png() {
    let soklenn_path = "/Users/muhammadachyadirahmat/Developer/janjiyan/data/qris-soklenn.jpeg";
    let soklenn_bytes = std::fs::read(soklenn_path).expect("Soklenn QRIS image fixture should exist");
    let decoded = decode_qr_image(&soklenn_bytes)
        .expect("image decode should succeed")
        .expect("QR grid should be detected in Soklenn QRIS JPEG");
    let info = check_static_qris(&decoded).expect("Soklenn QRIS payload should be valid static QRIS");
    assert!(!info.merchant_name.is_empty());

    let synthetic = make_qris("00020101021153033605802ID5912TOKO SEPATU 6007JAKARTA");
    let png = encode_qr_png(&synthetic);
    let decoded_png = decode_qr_image(&png)
        .expect("PNG decode should succeed")
        .expect("QR grid should be detected in generated PNG");
    assert_eq!(decoded_png, synthetic);
}

#[test]
fn maps_place_id_and_ssrf_guard_work() {
    assert!(is_place_id("ChIJN1t_tDeuEmsRUsoyG83frY4"));
    assert!(!is_place_id("not-a-place-id"));

    let ftid_pid = place_id_from_feature_id("0x2e69f5d2e764b12d:0x3d2ad6e1e0e9bcc8")
        .expect("valid feature ID should convert to Place ID");
    assert!(!ftid_pid.is_empty());

    let from_query = place_id_from_url(
        "https://www.google.com/maps/search/?api=1&query=Soklenn&query_place_id=ChIJN1t_tDeuEmsRUsoyG83frY4",
    );
    assert_eq!(from_query.as_deref(), Some("ChIJN1t_tDeuEmsRUsoyG83frY4"));

    let from_ftid = place_id_from_url(
        "https://www.google.com/maps/place/Soklenn/data=!4m2!3m1!1s0x2e69f5d2e764b12d:0x3d2ad6e1e0e9bcc8",
    );
    assert_eq!(from_ftid, Some(ftid_pid));

    assert!(is_maps_url("https://maps.app.goo.gl/AbCdEf123"));
    assert!(is_maps_url("https://www.google.co.id/maps/place/Soklenn"));
    assert!(!is_maps_url("http://maps.app.goo.gl/AbCdEf123"));
    assert!(!is_maps_url("https://evil.example.com/maps/place/Soklenn"));

    assert_eq!(
        google_review_url("ChIJN1t_tDeuEmsRUsoyG83frY4"),
        "https://search.google.com/local/writereview?placeid=ChIJN1t_tDeuEmsRUsoyG83frY4"
    );

    let code = new_owner_code("soklenn", 42);
    assert_eq!(code, "soklenn-0042");
    assert_eq!(
        owner_opt_in_link("628111222333", &code),
        "https://wa.me/628111222333?text=daftar%20soklenn-0042"
    );
}

#[laravel::test]
async fn maps_resolver_follows_google_redirects_without_network(app: Application) {
    app.scope(async || {
        let http = client::fake().with(
            "maps.app.goo.gl/*",
            client::response().status(302).header(
                "location",
                "https://www.google.com/maps/place/Soklenn/@-1.26,116.83,17z/data=!4m2!3m1!1s0x2df1471099000001:0x123456789abcdef0",
            ),
        );

        let (pid, resolved_url) = resolve_place_id("https://maps.app.goo.gl/SoklennShort").await;
        assert!(pid.is_some());
        assert!(resolved_url.contains("www.google.com/maps"));
        http.assert_sent_count(1);

        let (blocked_pid, _) = resolve_place_id("https://127.0.0.1/admin").await;
        assert!(blocked_pid.is_none());
        http.assert_sent_count(1);
    })
    .await;
}

fn app_with_wa_number() -> Application {
    app::testing::configure()
        .with_env("JANJIYAN_WA_NUMBER", "628111222333")
        .create()
}

#[laravel::test(app = app_with_wa_number)]
async fn onboarding_steps_4_to_6_save_qris_maps_and_wa_opt_in(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;

    // Complete step 1 to establish active wizard shop in session
    let step1_res = app
        .post("/mulai")
        .acting_as(&owner)
        .from("/mulai")
        .form([
            ("name", "Soklenn Uji"),
            ("slug", "soklenn-uji"),
            ("accent_color", "#141414"),
            ("branch_name", "Pusat"),
            ("whatsapp", "081234567890"),
        ])
        .await;
    step1_res.assert_redirect_to("/mulai/jam");

    let shop = Shop::first_where(Shop::slug.eq("soklenn-uji"))
        .await?
        .expect("shop should exist");

    // Step 4: reject invalid QRIS string
    app.post("/mulai/qris")
        .acting_as(&owner)
        .with_cookies_from(&step1_res)
        .from("/mulai/qris")
        .form([("qris", "000201010211INVALID")])
        .await
        .assert_redirect_back_with_errors(&["qris"]);

    // Step 4: reject image without QR code
    app.post("/mulai/qris")
        .acting_as(&owner)
        .with_cookies_from(&step1_res)
        .from("/mulai/qris")
        .attach("image", Attachment::fake_image("blank.png", 120, 120))
        .await
        .assert_redirect_back_with_errors(&["image"]);

    // Step 4: accept real Soklenn QRIS JPEG image upload and decode server-side
    let soklenn_bytes = std::fs::read("/Users/muhammadachyadirahmat/Developer/janjiyan/data/qris-soklenn.jpeg")
        .expect("Soklenn QRIS JPEG fixture should exist");
    let step4_res = app
        .post("/mulai/qris")
        .acting_as(&owner)
        .with_cookies_from(&step1_res)
        .from("/mulai/qris")
        .attach("image", Attachment::from_data(soklenn_bytes, "qris-soklenn.jpeg"))
        .await;
    step4_res.assert_redirect_to("/mulai/maps");

    let after_qris = Shop::find_or_fail(shop.id).await?;
    assert!(
        after_qris
            .qris_static
            .as_deref()
            .is_some_and(|q| q.starts_with("000201")),
        "qris_static should be saved from decoded JPEG"
    );

    // Step 5: reject arbitrary non-Google host (SSRF protection)
    app.post("/mulai/maps")
        .acting_as(&owner)
        .with_cookies_from(&step4_res)
        .from("/mulai/maps")
        .form([("maps", "https://evil.example.com/maps/place/foo")])
        .await
        .assert_redirect_back_with_errors(&["maps"]);

    // Step 5: resolve short Google Maps link via HTTP fake and save Place ID + URL
    let _http = client::fake().with(
        "maps.app.goo.gl/*",
        client::response().status(302).header(
            "location",
            "https://www.google.com/maps/search/?api=1&query=Soklenn+Uji&query_place_id=ChIJN1t_tDeuEmsRUsoyG83frY4",
        ),
    );
    let step5_res = app
        .post("/mulai/maps")
        .acting_as(&owner)
        .with_cookies_from(&step4_res)
        .from("/mulai/maps")
        .form([("maps", "https://maps.app.goo.gl/SoklennTest")])
        .await;
    step5_res.assert_redirect_to("/mulai/wa");

    let after_maps = Shop::find_or_fail(shop.id).await?;
    assert_eq!(
        after_maps.google_place_id.as_deref(),
        Some("ChIJN1t_tDeuEmsRUsoyG83frY4")
    );
    assert_eq!(
        after_maps.maps_url.as_deref(),
        Some("https://maps.app.goo.gl/SoklennTest")
    );

    // Step 6: render owner WA opt-in link and persist 24h verification code
    let step6_res = app
        .get("/mulai/wa")
        .acting_as(&owner)
        .with_cookies_from(&step5_res)
        .await;
    step6_res.assert_ok().assert_view_is("wizard.step6");

    let after_wa = Shop::find_or_fail(shop.id).await?;
    let code = after_wa
        .owner_wa_code
        .as_deref()
        .expect("owner_wa_code should be persisted");
    assert!(code.starts_with("soklenn-uji-"), "unexpected code: {code}");
    assert!(after_wa.owner_wa_code_expires_at.is_some());

    let expected_link = format!("https://wa.me/628111222333?text=daftar%20{code}");
    step6_res.assert_see(&expected_link).assert_see(code);

    Ok(())
}
