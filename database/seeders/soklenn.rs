use std::io::Cursor;

use image::{ImageFormat, Rgb, RgbImage};
use laravel::db::seeder;
use laravel::model::{create, update};

use crate::models::{
    Branch, GalleryPhoto, LoyaltyMilestone, LoyaltyMode, LoyaltyProgram, LoyaltyRewardType, OpeningHours, PickupZone,
    Plan, Service, Shop, ShopMember, ShopPhoto, ShopRole, User,
};
use crate::services::qris;
use crate::services::uploads::{self, UploadKind};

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

    Ok(())
}
