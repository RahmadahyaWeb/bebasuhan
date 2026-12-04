use app::models::{Branch, Customer, DeliveryKind, Order, OrderSource, PayStatus, Shop};
use app::services::qris::{
    check_static_qris, crc16, decode_qr_image, parse_tlv, render_qr_png_bytes, render_qr_png_data_url, render_qr_svg,
    to_dynamic_qris,
};
use app::support::order_code::{new_order_code, new_track_token};
use app::support::order_status::OrderStatus;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

fn tlv(tag: &str, value: &str) -> String {
    format!("{tag}{:02}{value}", value.len())
}

fn synthetic_static_qris() -> String {
    let merchant = format!("{}{}", tlv("00", "ID.CO.QRIS.WWW"), tlv("01", "936000000000000001"));
    let body = format!(
        "{}{}{}{}{}{}{}{}6304",
        tlv("00", "01"),
        tlv("01", "11"),
        tlv("26", &merchant),
        tlv("52", "7299"),
        tlv("53", "360"),
        tlv("58", "ID"),
        tlv("59", "TOKO CONTOH"),
        tlv("60", "BANJARBARU"),
    );
    format!("{body}{}", crc16(&body))
}

#[test]
fn dynamic_qris_converts_real_soklenn_qris_and_verifies_crc_and_qr_roundtrip() {
    let soklenn_bytes = std::fs::read("/Users/muhammadachyadirahmat/Developer/janjiyan/data/qris-soklenn.jpeg")
        .expect("real Soklenn QRIS fixture should exist");
    let static_payload = decode_qr_image(&soklenn_bytes)
        .expect("image decode should succeed")
        .expect("Soklenn QRIS QR should decode");

    let info = check_static_qris(&static_payload).expect("Soklenn QRIS should be valid static QRIS");
    assert!(!info.merchant_name.is_empty());

    let dyn_qris = to_dynamic_qris(&static_payload, 75_000).expect("dynamic QRIS generation should succeed");
    assert_eq!(dyn_qris.amount, 75_000);
    assert_eq!(dyn_qris.merchant_name, info.merchant_name);

    let entries = parse_tlv(&dyn_qris.qris).expect("dynamic QRIS TLV should parse");
    let find_tag = |tag: &str| entries.iter().find(|e| e.tag == tag).map(|e| e.value.as_str());
    assert_eq!(find_tag("01"), Some("12"));
    assert_eq!(find_tag("54"), Some("75000"));
    assert_eq!(find_tag("58"), Some("ID"));

    let pos_54 = entries.iter().position(|e| e.tag == "54").unwrap();
    let pos_58 = entries.iter().position(|e| e.tag == "58").unwrap();
    assert!(pos_54 < pos_58, "tag 54 must precede tag 58");

    let last = entries.last().unwrap();
    assert_eq!(last.tag, "63");
    assert_eq!(
        crc16(&dyn_qris.qris[..dyn_qris.qris.len() - 4]),
        last.value.to_ascii_uppercase()
    );

    let png = render_qr_png_bytes(&dyn_qris.qris, 512).expect("PNG render should succeed");
    let decoded_back = decode_qr_image(&png)
        .expect("PNG decode should succeed")
        .expect("rendered QR PNG should decode");
    assert_eq!(decoded_back, dyn_qris.qris);

    let data_url = render_qr_png_data_url(&dyn_qris.qris).expect("data URL render should succeed");
    assert!(data_url.starts_with("data:image/png;base64,"));

    let svg = render_qr_svg(&dyn_qris.qris, 280).expect("SVG render should succeed");
    assert!(svg.contains("<svg"));
    assert!(svg.contains("</svg>"));
}

#[test]
fn dynamic_qris_rejects_invalid_amounts_and_non_static_inputs() {
    let good = synthetic_static_qris();

    assert!(to_dynamic_qris(&good, 0).is_err());
    assert!(to_dynamic_qris(&good, -5000).is_err());
    assert!(to_dynamic_qris(&good, 10_000_000_000_000).is_err());

    let dyn_once = to_dynamic_qris(&good, 45_000).expect("valid static QRIS converts once");
    assert!(
        to_dynamic_qris(&dyn_once.qris, 50_000).is_err(),
        "already-dynamic QRIS must be rejected"
    );
}

#[laravel::test]
async fn tracking_page_shows_dynamic_qris_while_unpaid_and_hides_when_lunas(app: Application) -> laravel::Result<()> {
    let static_qris = synthetic_static_qris();
    let shop = create!(Shop {
        slug: "qris-track-shop",
        name: "QRIS Track Shop",
        accent_color: "#16423c",
        timezone: "Asia/Jakarta",
        qris_static: Some(static_qris),
        order_prefix: "QRS",
    })
    .await?;
    let branch = create!(Branch {
        shop: &shop,
        name: "Pusat",
    })
    .await?;
    let customer = create!(Customer {
        shop: &shop,
        name: "Rani",
        phone: "6281234500001",
    })
    .await?;

    let mut order = create!(Order {
        shop: &shop,
        branch: &branch,
        customer: &customer,
        code: new_order_code("QRS"),
        track_token: new_track_token(),
        source: OrderSource::Online,
        status: OrderStatus::Diterima,
        pay_status: PayStatus::BelumBayar,
        delivery: DeliveryKind::AntarSendiri,
        subtotal: 55_000,
        total: 55_000,
    })
    .await?;

    app.get(format!("/t/{}", order.track_token))
        .header("host", "qris-track-shop.localhost:8000")
        .await
        .assert_ok()
        .assert_see("Bayar dengan QRIS")
        .assert_see("TOKO CONTOH")
        .assert_see("Rp55.000")
        .assert_see("data:image/png;base64,")
        .assert_see("Simpan gambar QR");

    update!(order {
        pay_status: PayStatus::Lunas,
        paid_at: Some(laravel::now()),
    })
    .await?;

    app.get(format!("/t/{}", order.track_token))
        .header("host", "qris-track-shop.localhost:8000")
        .await
        .assert_ok()
        .assert_dont_see("Bayar dengan QRIS")
        .assert_dont_see("data:image/png;base64,");

    Ok(())
}
