use laravel::auth::{Access, policy};
use laravel::db::{self, values};
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::config::janjiyan::JanjiyanConfig;
use crate::models::User;
use crate::support::shop_rules::normalize_whatsapp;

pub const PLATFORM_SETTINGS_ID: u64 = 1;
pub const DEFAULT_HOURLY_LIMIT: i32 = 30;
pub const DEFAULT_DAILY_LIMIT: i32 = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum WaSlot {
    Primary,
    Backup,
}

#[model]
pub struct PlatformSetting {
    pub id: u64,
    #[default]
    pub active_wa_slot: WaSlot,
    pub primary_wa_number: Option<String>,
    pub backup_wa_number: Option<String>,
    #[default]
    pub wa_device_status: String,
    pub wa_last_checked_at: Option<Timestamp>,
    pub wa_failover_at: Option<Timestamp>,
    #[default]
    pub hourly_limit: i32,
    #[default]
    pub daily_limit: i32,
    pub updated_at: Timestamp,
}

impl PlatformSetting {
    pub async fn singleton() -> laravel::Result<Self> {
        if let Some(existing) = Self::find(PLATFORM_SETTINGS_ID).await? {
            return Ok(existing);
        }

        let cfg = laravel::config();
        let janjiyan = cfg.section::<JanjiyanConfig>();
        let primary = janjiyan.wa_number.as_deref().and_then(normalize_whatsapp);
        let backup = janjiyan.wa_number_backup.as_deref().and_then(normalize_whatsapp);

        db::table("platform_settings")
            .insert_or_ignore([values! {
                id: PLATFORM_SETTINGS_ID,
                active_wa_slot: "primary",
                primary_wa_number: primary,
                backup_wa_number: backup,
                wa_device_status: "unknown",
                hourly_limit: DEFAULT_HOURLY_LIMIT,
                daily_limit: DEFAULT_DAILY_LIMIT,
                updated_at: laravel::now(),
            }])
            .await?;

        Self::find_or_fail(PLATFORM_SETTINGS_ID).await
    }

    /// Returns the currently active Bebasuhan platform WA number (primary or backup, PRD R2, T4.06).
    pub async fn active_wa_number() -> laravel::Result<Option<String>> {
        let settings = Self::singleton().await?;
        let cfg = laravel::config();
        let janjiyan = cfg.section::<JanjiyanConfig>();
        let num = match settings.active_wa_slot {
            WaSlot::Primary => settings
                .primary_wa_number
                .as_deref()
                .or(janjiyan.wa_number.as_deref())
                .and_then(normalize_whatsapp),
            WaSlot::Backup => settings
                .backup_wa_number
                .as_deref()
                .or(janjiyan.wa_number_backup.as_deref())
                .and_then(normalize_whatsapp),
        };
        Ok(num)
    }

    /// In backup failover mode, returns `wa_failover_at` so only re-opted-in customers receive automated notices.
    pub async fn min_optin_timestamp() -> laravel::Result<Option<Timestamp>> {
        let settings = Self::singleton().await?;
        if settings.active_wa_slot != WaSlot::Backup {
            return Ok(None);
        }
        Ok(Some(settings.wa_failover_at.unwrap_or_else(|| {
            Timestamp::from_second(0).expect("unix epoch timestamp")
        })))
    }
}

pub struct PlatformSettingPolicy;

#[policy]
impl PlatformSettingPolicy {
    pub fn view(user: &User, _setting: &PlatformSetting) -> Access {
        if user.is_admin {
            Access::allow()
        } else {
            Access::deny("Hanya super-admin yang bisa melihat pengaturan platform.")
        }
    }

    pub fn update(user: &User, _setting: &PlatformSetting) -> Access {
        if user.is_admin {
            Access::allow()
        } else {
            Access::deny("Hanya super-admin yang bisa mengubah pengaturan platform.")
        }
    }
}

#[factory(PlatformSetting)]
pub struct PlatformSettingFactory;

impl PlatformSettingFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<PlatformSetting> {
        create!(PlatformSetting {
            active_wa_slot: WaSlot::Primary,
            wa_device_status: "unknown",
            hourly_limit: DEFAULT_HOURLY_LIMIT,
            daily_limit: DEFAULT_DAILY_LIMIT,
            updated_at: laravel::now(),
        })
    }
}
