use std::io::Cursor;

use image::{ImageFormat, Rgb, RgbImage};
use laravel::db::{self, Json, seeder};
use laravel::model::{create, update};

use crate::actions::billing;
use crate::actions::campaigns::{self, ManualCampaignInput};
use crate::actions::loyalty;
use crate::models::{
    Branch, GalleryPhoto, LoyaltyMilestone, LoyaltyMode, LoyaltyProgram, LoyaltyRewardType, OpeningHours, PickupZone,
    Plan, Service, Shop, ShopMember, ShopPhoto, ShopRole, User,
};
use crate::models::{
    Customer, CustomerTag, DeliveryKind, Expense, ExpenseCategory, Order, OrderItem, OrderSource, PayStatus, Review,
    Voucher, VoucherType,
};
use crate::models::{InvoiceStatus, ProPeriod, StandeeRequest, StandeeStatus, SubscriptionPayment};
use crate::services::qris;
use crate::services::uploads::{self, UploadKind};
use crate::support::format::{add_days, today_in};
use crate::support::order_rules::ItemServiceSnapshot;
use crate::support::order_status::OrderStatus;
use crate::support::tenant::ShopScope;
use laravel::time::{Timestamp, ToSpan};

const SOKLENN_ADDRESS: &str = "Jl. Ambulung, Kemuning, Kec. Banjarbaru Selatan, Kota Banjar Baru, Kalimantan Selatan";
const SOKLENN_DESCRIPTION: &str = "Cuci sepatu di Banjarbaru. Regular Clean sampai Deep Clean, dikerjakan tangan satu per satu. Bisa antar sendiri atau dijemput.";

fn default_soklenn_qris() -> String {
    let body = "00020101021126400014ID.CO.QRIS.WWW01189360000000000000015204729953033605802ID5912SOKLENN CARE6010BANJARBARU6304";
    format!("{body}{}", qris::crc16(body))
}

async fn seed_placeholder(
    kind: UploadKind,
    width: u32,
    height: u32,
    base: [u8; 3],
    accent: [u8; 3],
) -> laravel::Result<String> {
    let mut img = RgbImage::from_pixel(width, height, Rgb(base));
    for x in 0..width {
        for y in 0..height {
            if (x / 40 + y / 40) % 4 == 0 {
                img.put_pixel(x, y, Rgb(accent));
            }
        }
    }
    let mut buf = Cursor::new(Vec::new());
    img.write_to(&mut buf, ImageFormat::Png)
        .map_err(|e| laravel::Error::msg(format!("Failed to build placeholder image: {e}")))?;

    let saved = uploads::save_image(kind, buf.into_inner())
        .await?
        .map_err(|e| laravel::Error::msg(format!("Failed to store placeholder image: {e}")))?;
    Ok(saved)
}

/// Seed Soklenn (Banjarbaru, WITA) idempotently for local development and tests.
#[seeder(without_events)]
pub async fn soklenn() -> laravel::Result<()> {
    let mut shop = Shop::first_or_create(
        Shop::slug.eq("soklenn"),
        create!(Shop {
            name: "Soklenn",
            accent_color: "#16423c",
            timezone: "Asia/Makassar",
            order_prefix: "SKL",
            plan: Plan::Pro,
            warranty_days: 7,
            pickup_reminder_days: Some(3),
            storage_fee_start_days: Some(7),
            storage_fee_per_day: 5_000,
            ..
        }),
    )
    .await?;

    if shop.description.is_none() || shop.opening_hours.is_none() || shop.logo.is_none() || shop.qris_static.is_none() {
        let description = shop
            .description
            .clone()
            .unwrap_or_else(|| SOKLENN_DESCRIPTION.to_owned());
        let instagram = shop.instagram.clone().unwrap_or_else(|| "soklenn.store".to_owned());
        let tiktok = shop.tiktok.clone().unwrap_or_else(|| "soklenn.store".to_owned());
        let opening_hours = shop.opening_hours.clone().unwrap_or_else(OpeningHours::default_daily);
        let qris_static = shop.qris_static.clone().unwrap_or_else(default_soklenn_qris);
        let logo = match shop.logo.clone() {
            Some(existing) => Some(existing),
            None => Some(seed_placeholder(UploadKind::Logo, 320, 320, [22, 66, 60], [32, 92, 84]).await?),
        };

        update!(shop {
            description,
            instagram,
            tiktok,
            opening_hours,
            qris_static,
            logo,
        })
        .await?;
    }

    if shop.warranty_days == 0 && shop.pickup_reminder_days.is_none() && shop.storage_fee_start_days.is_none() {
        update!(shop {
            warranty_days: 7,
            pickup_reminder_days: Some(3),
            storage_fee_start_days: Some(7),
            storage_fee_per_day: 5_000,
        })
        .await?;
    }

    let existing_branch = Branch::first_where(Branch::shop_id.eq(shop.id)).await?;
    if existing_branch.is_none() {
        create!(Branch {
            shop: &shop,
            name: "Soklenn Banjarbaru",
            address: Some(SOKLENN_ADDRESS.to_owned()),
            whatsapp: Some("6281234567890".to_owned()),
        })
        .await?;
    }

    let owner = User::first_or_create(
        User::email.eq("owner@soklenn.test"),
        create!(User {
            name: "Owner Soklenn",
            email_verified_at: laravel::now(),
            password: "password",
            ..
        }),
    )
    .await?;

    ShopMember::first_or_create(
        ShopMember::shop_id.eq(shop.id) & ShopMember::user_id.eq(owner.id),
        create!(ShopMember {
            role: ShopRole::Owner,
            ..
        }),
    )
    .await?;

    // Phase 5 local checks: a second outlet plus a staffer locked to the main one.
    let main_branch = Branch::query()
        .filter(Branch::shop_id.eq(shop.id))
        .order_by(Branch::id.asc())
        .first_or_fail()
        .await?;
    Branch::first_or_create(
        Branch::shop_id.eq(shop.id) & Branch::name.eq("Soklenn Martapura"),
        create!(Branch {
            whatsapp: Some("6281234567891".to_owned()),
            ..
        }),
    )
    .await?;
    let staff = User::first_or_create(
        User::email.eq("staf@soklenn.test"),
        create!(User {
            name: "Staf Soklenn",
            email_verified_at: laravel::now(),
            password: "password",
            ..
        }),
    )
    .await?;
    ShopMember::first_or_create(
        ShopMember::shop_id.eq(shop.id) & ShopMember::user_id.eq(staff.id),
        create!(ShopMember {
            role: ShopRole::Staf,
            branch_id: Some(main_branch.id),
            ..
        }),
    )
    .await?;

    let services = Service::query().filter(Service::shop_id.eq(shop.id)).get().await?;
    if services.is_empty() {
        let p1 = seed_placeholder(UploadKind::Service, 480, 480, [232, 232, 232], [212, 212, 212]).await?;
        let p2 = seed_placeholder(UploadKind::Service, 480, 480, [220, 226, 224], [198, 210, 206]).await?;
        create!([
            Service {
                shop: &shop,
                name: "Regular Clean",
                price: 30_000,
                est_days: 4,
                photo: Some(p1),
                sort_order: 0,
            },
            Service {
                shop: &shop,
                name: "Deep Clean",
                price: 40_000,
                est_days: 4,
                photo: Some(p2),
                sort_order: 1,
            },
        ])
        .await?;
    }

    let has_gallery = GalleryPhoto::query()
        .filter(GalleryPhoto::shop_id.eq(shop.id))
        .exists()
        .await?;
    if !has_gallery {
        let captions = [
            "Deep Clean, sneakers putih",
            "Regular Clean, sepatu kanvas",
            "Deep Clean, sepatu kulit",
        ];
        for (idx, caption) in captions.into_iter().enumerate() {
            let before_photo =
                seed_placeholder(UploadKind::Gallery, 640, 640, [190, 186, 180], [170, 165, 158]).await?;
            let after_photo = seed_placeholder(UploadKind::Gallery, 640, 640, [242, 242, 242], [228, 228, 228]).await?;
            create!(GalleryPhoto {
                shop: &shop,
                before_photo,
                after_photo,
                caption: Some(caption.to_owned()),
                sort_order: idx as i32,
            })
            .await?;
        }
    }

    let has_shop_photos = ShopPhoto::query()
        .filter(ShopPhoto::shop_id.eq(shop.id))
        .exists()
        .await?;
    if !has_shop_photos {
        let captions = [
            "Workshop Soklenn Banjarbaru",
            "Rak pengeringan khusus sepatu",
            "Pembersihan detail midsole & upper",
        ];
        for (idx, caption) in captions.into_iter().enumerate() {
            let photo = seed_placeholder(UploadKind::Gallery, 640, 640, [226, 230, 228], [208, 214, 212]).await?;
            create!(ShopPhoto {
                shop: &shop,
                photo,
                caption: Some(caption.to_owned()),
                sort_order: idx as i32,
            })
            .await?;
        }
    }

    let existing_zones = PickupZone::query()
        .filter(PickupZone::shop_id.eq(shop.id))
        .get()
        .await?;
    for (idx, (name, fee)) in [
        ("Banjarbaru (sampai 5 km)", 10_000),
        ("Luar Banjarbaru (Martapura, Landasan Ulin)", 20_000),
    ]
    .into_iter()
    .enumerate()
    {
        if !existing_zones.iter().any(|z| z.name == name) {
            create!(PickupZone {
                shop: &shop,
                name,
                fee,
                sort_order: idx as i32,
            })
            .await?;
        }
    }

    let existing_loyalty = LoyaltyProgram::first_where(LoyaltyProgram::shop_id.eq(shop.id)).await?;
    if let Some(mut program) = existing_loyalty {
        if program.card_accent_color == "#ea580c" {
            update!(program {
                card_accent_color: "#c2410c",
            })
            .await?;
        }
    } else {
        create!(LoyaltyProgram {
            shop: &shop,
            active: true,
            mode: LoyaltyMode::PerPasang,
            target_stamps: 10,
            card_title: "Kartu Stempel Soklenn",
            card_bg_color: "#16423c",
            card_accent_color: "#c2410c",
            card_columns: 5,
            card_note: Some("Kumpulkan stempel tiap pasang sepatu selesai & lunas.".to_owned()),
            reward_type: LoyaltyRewardType::Persen,
            reward_value: 50,
            reward_label: "Diskon 50% cuci berikutnya",
        })
        .await?;

        create!([
            LoyaltyMilestone {
                shop: &shop,
                stamp_number: 5,
                badge_text: "15%",
                reward_type: LoyaltyRewardType::Persen,
                reward_value: 15,
                reward_label: "Diskon 15%",
            },
            LoyaltyMilestone {
                shop: &shop,
                stamp_number: 10,
                badge_text: "FREE",
                reward_type: LoyaltyRewardType::Persen,
                reward_value: 100,
                reward_label: "Gratis 1x Regular Clean",
            },
        ])
        .await?;
    }

    if !shop.google_place_id.as_deref().is_some_and(|p| !p.is_empty()) {
        update!(shop {
            google_place_id: Some("ChIJN1t_tDeuEmsRUsoyG83frY4".to_owned())
        })
        .await?;
    }
    seed_phase6(&shop, &owner).await?;
    seed_phase7(&shop, &owner, &main_branch).await?;

    Ok(())
}

/// Phase 7 local checks: a super-admin account, a Pro invoice waiting for review and a standee request.
async fn seed_phase7(shop: &Shop, owner: &User, branch: &Branch) -> laravel::Result<()> {
    // A known-password super-admin must never reach production.
    if !laravel::config().app.env.is_production() {
        User::first_or_create(
            User::email.eq("admin@bebasuhan.test"),
            create!(User {
                name: "Admin Bebasuhan",
                email_verified_at: laravel::now(),
                password: "password",
                is_admin: true,
                ..
            }),
        )
        .await?;
    }

    let has_invoice = SubscriptionPayment::query()
        .filter(
            SubscriptionPayment::shop_id.eq(shop.id)
                & SubscriptionPayment::status.eq(InvoiceStatus::MenungguVerifikasi),
        )
        .count()
        .await?
        > 0;
    if !has_invoice {
        let proof = seed_placeholder(UploadKind::Billing, 480, 640, [236, 236, 236], [210, 210, 210]).await?;
        let now: Timestamp = laravel::now().into();
        create!(SubscriptionPayment {
            shop_id: shop.id,
            number: billing::new_invoice_number(now),
            period: ProPeriod::Tahunan,
            branch_count: 2,
            unit_price: billing::PRO_YEARLY,
            total: billing::PRO_YEARLY * 2,
            status: InvoiceStatus::MenungguVerifikasi,
            proof_path: Some(proof),
            proof_uploaded_at: Some(now),
            expires_at: now + 72.hours(),
            created_by: Some(owner.id),
        })
        .await?;
    }

    let has_standee = StandeeRequest::query()
        .filter(StandeeRequest::shop_id.eq(shop.id))
        .count()
        .await?
        > 0;
    if !has_standee {
        create!(StandeeRequest {
            shop_id: shop.id,
            branch_id: branch.id,
            recipient_name: "Owner Soklenn",
            phone: "6281234567890",
            address: SOKLENN_ADDRESS,
            quantity: 2,
            free_quantity: 0,
            status: StandeeStatus::Baru,
            created_by: Some(owner.id),
        })
        .await?;
    }
    Ok(())
}

/// (name, phone, orders as days-ago, pairs per order, branch index, tags, note, opt-out)
type DemoCustomer = (
    &'static str,
    &'static str,
    &'static [i64],
    i32,
    usize,
    &'static [&'static str],
    Option<&'static str>,
    bool,
);

/// Phase 6 demo data: customers across segments, vouchers, a campaign queue, a review and expenses.
/// Guarded by the HEMAT10 voucher so re-running changes nothing.
async fn seed_phase6(shop: &Shop, owner: &User) -> laravel::Result<()> {
    let seeded = Voucher::query()
        .filter(Voucher::shop_id.eq(shop.id) & Voucher::code.eq("HEMAT10"))
        .exists()
        .await?;
    if !seeded {
        // all or nothing, so a failed run can be re-run without clashing order codes
        db::transaction(async |_| seed_phase6_rows(shop, owner).await).await?;
    }
    award_demo_stamps(shop).await
}

/// Stamps for finished, paid demo orders, oldest first. Safe to repeat: an order is stamped once.
async fn award_demo_stamps(shop: &Shop) -> laravel::Result<()> {
    let orders = Order::query()
        .filter(Order::shop_id.eq(shop.id) & Order::code.like("SKL-DEMO%"))
        .order_by(Order::created_at.asc())
        .get()
        .await?;
    for order in orders {
        loyalty::award_stamps_for_order(shop.id, order.id).await?;
    }
    Ok(())
}

async fn seed_phase6_rows(shop: &Shop, owner: &User) -> laravel::Result<()> {
    let branches = Branch::query()
        .filter(Branch::shop_id.eq(shop.id))
        .order_by(Branch::id.asc())
        .get()
        .await?;
    let now: Timestamp = laravel::now().into();
    let days_ago = |d: i64| Timestamp::from_second(now.as_second() - d * 86_400).unwrap_or(now);
    // Recent orders (≤ 30 days) land inside this month so the report has numbers on any day.
    let days_into_month = i64::from(today_in(&shop.timezone).day()) - 1;

    let people: [DemoCustomer; 5] = [
        (
            "Andi Pratama",
            "6281350000001",
            &[2, 20, 40, 75],
            2,
            0,
            &["vip", "sneakers putih"],
            Some("Suka hasil wangi lemon."),
            false,
        ),
        ("Siti Rahma", "6281350000002", &[1], 1, 0, &[], None, false),
        (
            "Budi Santoso",
            "6281350000003",
            &[80, 95],
            1,
            1,
            &["kantor"],
            None,
            false,
        ),
        (
            "Dewi Lestari",
            "6281350000004",
            &[5, 30, 60],
            3,
            1,
            &["langganan"],
            Some("Antar jemput di kantor."),
            false,
        ),
        ("Rizky Maulana", "6281350000005", &[10], 1, 0, &[], None, true),
    ];
    let mut seq = 0;
    let mut first_done: Option<Order> = None;
    for (name, phone, orders, pairs, branch_idx, tags, note, opt_out) in people {
        let mut customer = Customer::first_or_create(
            Customer::shop_id.eq(shop.id) & Customer::phone.eq(phone),
            create!(Customer { name, .. }),
        )
        .await?;
        update!(customer {
            note: note.map(str::to_owned),
            promo_opt_out: opt_out,
            birth_date: (name == "Siti Rahma")
                .then(|| add_days(today_in(&shop.timezone), 1))
                .map(|d| format!("1998-{:02}-{:02}", d.month(), d.day())
                    .parse::<laravel::time::civil::Date>()
                    .unwrap()),
        })
        .await?;
        for tag in tags {
            CustomerTag::first_or_create(
                CustomerTag::customer_id.eq(customer.id) & CustomerTag::tag.eq(*tag),
                create!(CustomerTag { shop_id: shop.id, .. }),
            )
            .await?;
        }
        for (n, ago) in orders.iter().enumerate() {
            seq += 1;
            let at = days_ago(if *ago <= 30 { (*ago).min(days_into_month) } else { *ago });
            let open = *ago < 3 && n == 0;
            let total = 40_000 * pairs;
            let order = create!(Order {
                shop,
                branch: &branches[branch_idx.min(branches.len() - 1)],
                customer: &customer,
                code: format!("SKL-DEMO{seq:02}"),
                track_token: format!("sokdemo{seq:02}{}", "x".repeat(13)),
                source: OrderSource::Toko,
                status: if open {
                    OrderStatus::Dicuci
                } else {
                    OrderStatus::Selesai
                },
                pay_status: if open { PayStatus::BelumBayar } else { PayStatus::Lunas },
                delivery: DeliveryKind::AntarSendiri,
                subtotal: total,
                pickup_fee: 0,
                total,
                est_days: 4,
                paid_at: (!open).then_some(at),
                completed_at: (!open).then_some(at),
                created_at: at,
            })
            .await?;
            for pair_no in 1..=pairs {
                create!(OrderItem {
                    shop,
                    order: &order,
                    pair_no,
                    services: Json(vec![ItemServiceSnapshot {
                        service_id: 0,
                        name: "Deep Clean".to_owned(),
                        price: 40_000,
                        est_days: 4
                    }]),
                    price: 40_000,
                })
                .await?;
            }
            if !open && first_done.is_none() {
                first_done = Some(order);
            }
        }
    }

    if let Some(order) = &first_done {
        create!(Review {
            shop,
            order,
            customer_id: order.customer_id,
            rating: 5,
            comment: Some("Sepatu putih bersih lagi, cepat dan rapi.".to_owned()),
        })
        .await?;
    }

    let tz = shop.timezone.as_str();
    create!([
        Voucher {
            shop,
            code: "HEMAT10",
            kind: VoucherType::Persen,
            value: 10,
            min_spend: 50_000,
            max_uses_per_customer: 1,
            active: true
        },
        Voucher {
            shop,
            code: "BARU15",
            kind: VoucherType::Nominal,
            value: 15_000,
            min_spend: 0,
            max_uses_per_customer: 1,
            segment: Some("baru".to_owned()),
            active: true
        },
    ])
    .await?;

    let today = today_in(tz);
    for (idx, (cat, amount, ago, note)) in [
        (ExpenseCategory::SabunBahan, 185_000, 1, "Sabun & sikat"),
        (ExpenseCategory::Listrik, 320_000, 3, "Token listrik"),
        (ExpenseCategory::Gaji, 1_500_000, 4, "Gaji mingguan"),
        (ExpenseCategory::Sewa, 750_000, 6, "Sewa ruko"),
    ]
    .into_iter()
    .enumerate()
    {
        // stays inside this month so the report shows it
        let date = add_days(today, -ago).max(today.first_of_month());
        create!(Expense {
            shop,
            branch: &branches[idx % branches.len()],
            category: cat,
            amount,
            expense_date: date,
            note: Some(note.to_owned()),
            created_by: Some(owner.id),
        })
        .await?;
    }

    let scope = ShopScope::for_user(owner, shop.id).await?;
    let _ = campaigns::create_manual(
        &scope,
        ManualCampaignInput {
            name: "Promo akhir tahun".to_owned(),
            segment: None,
            tag: None,
            template: "Halo {nama}, sepatu sudah waktunya dicuci lagi? Pesan di {link_toko}".to_owned(),
            voucher_id: None,
        },
    )
    .await?;
    Ok(())
}
