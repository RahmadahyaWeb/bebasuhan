#![allow(dead_code)]

use app::models::{
    Branch, Customer, DeliveryKind, Order, OrderItem, OrderSource, PayStatus, Plan, Shop, ShopMember, ShopRole, User,
};
use app::support::order_rules::ItemServiceSnapshot;
use app::support::order_status::OrderStatus;
use laravel::db::Json;
use laravel::model::create;

pub const APP_HOST: &str = "app.localhost:8000";

pub struct ShopFixture {
    pub shop: Shop,
    pub owner: User,
    pub staff: User,
    pub branch: Branch,
}

pub fn shop_host(shop: &Shop) -> String {
    format!("{}.localhost:8000", shop.slug)
}

pub async fn shop_fixture(slug: &str, prefix: &str, plan: Plan) -> laravel::Result<ShopFixture> {
    let owner = User::factory().create().await?;
    let staff = User::factory().create().await?;
    let shop = create!(Shop {
        slug,
        name: "Fase Lima Clean",
        accent_color: "#141414",
        timezone: "Asia/Jakarta",
        order_prefix: prefix,
        plan,
    })
    .await?;
    create!(ShopMember {
        shop: &shop,
        user: &owner,
        role: ShopRole::Owner
    })
    .await?;
    create!(ShopMember {
        shop: &shop,
        user: &staff,
        role: ShopRole::Staf
    })
    .await?;
    let branch = create!(Branch {
        shop: &shop,
        name: "Pusat",
        whatsapp: Some("6281111111111".to_owned()),
    })
    .await?;
    Ok(ShopFixture {
        shop,
        owner,
        staff,
        branch,
    })
}

pub async fn order_with_pairs(
    fx: &ShopFixture,
    branch: &Branch,
    code: &str,
    status: OrderStatus,
    pairs: i32,
) -> laravel::Result<(Order, Vec<OrderItem>)> {
    let customer = create!(Customer {
        shop: &fx.shop,
        name: "Rina Pelanggan",
        phone: format!("62812{:07}", code.bytes().map(u32::from).sum::<u32>()),
    })
    .await?;
    let total = 50_000 * pairs;
    let token = format!("{:0<22}", code.to_lowercase().replace('-', "t"));
    let order = create!(Order {
        shop: &fx.shop,
        branch,
        customer: &customer,
        code,
        track_token: token,
        source: OrderSource::Toko,
        status,
        pay_status: PayStatus::BelumBayar,
        delivery: DeliveryKind::AntarSendiri,
        subtotal: total,
        pickup_fee: 0,
        total,
        est_days: 3,
    })
    .await?;
    let mut items = Vec::new();
    for pair_no in 1..=pairs {
        items.push(
            create!(OrderItem {
                shop: &fx.shop,
                order: &order,
                pair_no,
                services: Json(vec![ItemServiceSnapshot {
                    service_id: 999_999,
                    name: "Deep Clean".to_owned(),
                    price: 50_000,
                    est_days: 3,
                }]),
                price: 50_000,
            })
            .await?,
        );
    }
    Ok((order, items))
}
