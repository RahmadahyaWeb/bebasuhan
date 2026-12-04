use std::collections::HashSet;

use app::models::{
    Branch, Customer, DeliveryKind, Order, OrderItem, OrderPhoto, OrderPhotoKind, OrderSource, OrderStatusLog, Shop,
};
use app::support::order_code::{
    CODE_ALPHABET, is_valid_order_code, is_valid_track_token, new_order_code, new_track_token,
};
use app::support::order_rules::ItemServiceSnapshot;
use app::support::order_status::OrderStatus;
use laravel::db::Json;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
fn order_code_format_excludes_lookalikes_and_tokens_have_22_chars() {
    let mut codes = HashSet::new();
    let mut tokens = HashSet::new();

    for _ in 0..500 {
        let code = new_order_code("SKL");
        assert!(is_valid_order_code(&code), "invalid code: {code}");
        assert!(code.starts_with("SKL-"));
        let suffix = &code[4..];
        assert_eq!(suffix.len(), 6);
        for ch in suffix.bytes() {
            assert!(CODE_ALPHABET.contains(&ch));
            assert!(!matches!(ch, b'0' | b'O' | b'1' | b'I' | b'L'));
        }
        codes.insert(code);

        let token = new_track_token();
        assert!(token.len() >= 22);
        assert!(is_valid_track_token(&token));
        tokens.insert(token);
    }

    assert_eq!(codes.len(), 500);
    assert_eq!(tokens.len(), 500);
}

#[laravel::test]
async fn order_tables_enforce_global_uniqueness_and_relations(_app: Application) -> laravel::Result<()> {
    let shop = create!(Shop {
        slug: "domain-shop",
        name: "Domain Shop",
        order_prefix: "DOM",
    })
    .await?;
    let branch = create!(Branch {
        shop: &shop,
        name: "Cabang 1",
    })
    .await?;
    let customer = create!(Customer {
        shop: &shop,
        name: "Budi Santoso",
        phone: "6281234567890",
    })
    .await?;

    let code = new_order_code(&shop.order_prefix);
    let token = new_track_token();

    let order = create!(Order {
        shop: &shop,
        branch: &branch,
        customer: &customer,
        code: &code,
        track_token: &token,
        source: OrderSource::Online,
        status: OrderStatus::MenungguKonfirmasi,
        delivery: DeliveryKind::AntarSendiri,
        subtotal: 40_000,
        total: 40_000,
        est_days: 4,
    })
    .await?;

    // Global unique constraint on code must reject duplicates even across shops.
    let other_shop = create!(Shop {
        slug: "domain-shop-2",
        name: "Domain Shop 2",
        order_prefix: "DOM",
    })
    .await?;
    let other_branch = create!(Branch {
        shop: &other_shop,
        name: "Cabang 2",
    })
    .await?;
    let other_customer = create!(Customer {
        shop: &other_shop,
        name: "Siti",
        phone: "6281234567891",
    })
    .await?;

    let dup_code = create!(Order {
        shop: &other_shop,
        branch: &other_branch,
        customer: &other_customer,
        code: &code,
        track_token: &new_track_token(),
        source: OrderSource::Toko,
        status: OrderStatus::Diterima,
        delivery: DeliveryKind::AntarSendiri,
        subtotal: 30_000,
        total: 30_000,
    })
    .await;
    assert!(dup_code.is_err());

    let dup_token = create!(Order {
        shop: &other_shop,
        branch: &other_branch,
        customer: &other_customer,
        code: &new_order_code("DOM"),
        track_token: &token,
        source: OrderSource::Toko,
        status: OrderStatus::Diterima,
        delivery: DeliveryKind::AntarSendiri,
        subtotal: 30_000,
        total: 30_000,
    })
    .await;
    assert!(dup_token.is_err());

    let item = create!(OrderItem {
        shop: &shop,
        order: &order,
        pair_no: 1,
        services: Json(vec![ItemServiceSnapshot {
            service_id: 1,
            name: "Deep Clean".to_owned(),
            price: 40_000,
            est_days: 4,
        }]),
        price: 40_000,
        condition_note: Some("Sol agak menguning".to_owned()),
    })
    .await?;

    create!(OrderStatusLog {
        shop: &shop,
        order: &order,
        to_status: OrderStatus::MenungguKonfirmasi,
    })
    .await?;

    create!(OrderPhoto {
        shop: &shop,
        order: &order,
        item_id: item.id,
        kind: OrderPhotoKind::Before,
        path: "order/testbefore123456789012.webp",
    })
    .await?;

    assert_eq!(order.items().count().await?, 1);
    assert_eq!(order.status_logs().count().await?, 1);
    assert_eq!(order.photos().count().await?, 1);

    Ok(())
}
