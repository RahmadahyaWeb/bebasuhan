use laravel::auth::{Access, policy};
use laravel::db;
use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Branch, Service, ShopMember, ShopRole, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Plan {
    Gratis,
    Pro,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ProPeriod {
    Bulanan,
    Tahunan,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DayHours {
    pub open: String,
    pub close: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, db::Json)]
pub struct OpeningHours {
    pub mon: Option<DayHours>,
    pub tue: Option<DayHours>,
    pub wed: Option<DayHours>,
    pub thu: Option<DayHours>,
    pub fri: Option<DayHours>,
    pub sat: Option<DayHours>,
    pub sun: Option<DayHours>,
}

impl OpeningHours {
    pub fn default_daily() -> Self {
        let day = Some(DayHours {
            open: "09:00".to_owned(),
            close: "18:00".to_owned(),
        });
        Self {
            mon: day.clone(),
            tue: day.clone(),
            wed: day.clone(),
            thu: day.clone(),
            fri: day.clone(),
            sat: day.clone(),
            sun: day,
        }
    }
}

#[model]
pub struct Shop {
    pub id: u64,
    pub slug: String,
    pub name: String,
    #[default]
    pub accent_color: String,
    #[default]
    pub timezone: String,
    pub opening_hours: Option<OpeningHours>,
    pub qris_static: Option<String>,
    pub maps_url: Option<String>,
    pub google_place_id: Option<String>,
    pub owner_wa_code: Option<String>,
    pub owner_wa_code_expires_at: Option<Timestamp>,
    pub owner_wa_phone: Option<String>,
    pub description: Option<String>,
    pub logo: Option<String>,
    pub banner: Option<String>,
    pub instagram: Option<String>,
    pub tiktok: Option<String>,
    #[default]
    pub order_prefix: String,
    #[default]
    pub plan: Plan,
    pub pro_until: Option<Timestamp>,
    pub pro_period: Option<ProPeriod>,
    pub pro_notice7_for: Option<Timestamp>,
    pub pro_notice1_for: Option<Timestamp>,
    pub suspended_at: Option<Timestamp>,
    pub suspend_reason: Option<String>,
    #[default]
    pub warranty_days: i32,
    pub pickup_reminder_days: Option<i32>,
    pub storage_fee_start_days: Option<i32>,
    #[default]
    pub storage_fee_per_day: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub branches: HasMany<Branch>,
    #[has_many]
    pub members: HasMany<ShopMember>,
    #[has_many]
    pub services: HasMany<Service>,
}

impl Shop {
    pub fn is_pro(&self) -> bool {
        self.plan == Plan::Pro
    }

    pub fn is_suspended(&self) -> bool {
        self.suspended_at.is_some()
    }
}

pub struct ShopPolicy;

#[policy]
impl ShopPolicy {
    pub async fn view(user: &User, shop: &Shop) -> laravel::Result<Access> {
        let Some((loaded_shop, member)) = ShopMember::find_active_for_user(user.id, shop.id).await? else {
            return Ok(Access::deny_as_not_found());
        };

        if loaded_shop.is_suspended() {
            return Ok(Access::deny("Toko ini sedang ditangguhkan oleh Bebasuhan."));
        }

        if member.role == ShopRole::Staf && !loaded_shop.is_pro() {
            return Ok(Access::deny("Akun staf hanya aktif saat toko memakai paket Pro."));
        }

        Ok(Access::allow())
    }

    pub async fn update(user: &User, shop: &Shop) -> laravel::Result<Access> {
        let Some((loaded_shop, member)) = ShopMember::find_active_for_user(user.id, shop.id).await? else {
            return Ok(Access::deny_as_not_found());
        };

        if loaded_shop.is_suspended() {
            return Ok(Access::deny("Toko ini sedang ditangguhkan oleh Bebasuhan."));
        }

        if !member.is_owner() {
            return Ok(Access::deny("Hanya owner yang bisa mengubah pengaturan toko."));
        }

        Ok(Access::allow())
    }
}

#[factory(Shop)]
pub struct ShopFactory;

impl ShopFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Shop> {
        let slug = format!("toko-{}", fake.unique().number::<u32>(10_000..=999_999));

        create!(Shop {
            slug,
            name: fake.company(),
            accent_color: "#16423c",
            timezone: "Asia/Jakarta",
            order_prefix: "BSH",
        })
    }

    pub fn pro(self) -> Self {
        self.state(|shop, _| shop.plan(Plan::Pro))
    }

    pub fn suspended(self) -> Self {
        self.state(|shop, _| shop.suspended_at(laravel::now()))
    }
}
