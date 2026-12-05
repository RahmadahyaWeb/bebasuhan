use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Service, Shop};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum LoyaltyMode {
    PerPasang,
    PerOrder,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AfterFullMode {
    AutoResetCarry,
    AutoReset,
    Stop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum StampIcon {
    Check,
    Star,
    Sparkle,
    Logo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum LoyaltyRewardType {
    Nominal,
    Persen,
    GratisLayanan,
}

#[model]
pub struct LoyaltyProgram {
    pub id: u64,
    pub shop_id: u64,
    #[default]
    pub active: bool,
    #[default]
    pub mode: LoyaltyMode,
    #[default]
    pub target_stamps: i32,
    #[default]
    pub after_full_mode: AfterFullMode,
    #[default]
    pub card_title: String,
    #[default]
    pub card_bg_color: String,
    #[default]
    pub card_accent_color: String,
    #[default]
    pub card_columns: i32,
    #[default]
    pub stamp_icon: StampIcon,
    pub card_note: Option<String>,
    #[default]
    pub reward_type: LoyaltyRewardType,
    #[default]
    pub reward_value: i32,
    #[default]
    pub reward_label: String,
    #[default]
    pub valid_days: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Shop>,
}

#[factory(LoyaltyProgram)]
pub struct LoyaltyProgramFactory;

impl LoyaltyProgramFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<LoyaltyProgram> {
        create!(LoyaltyProgram {
            shop: Shop::factory(),
            active: true,
            target_stamps: 10,
            card_title: "Kartu Stempel".to_owned(),
        })
    }
}

#[model]
pub struct LoyaltyMilestone {
    pub id: u64,
    pub shop_id: u64,
    pub stamp_number: i32,
    pub badge_text: String,
    #[default]
    pub reward_type: LoyaltyRewardType,
    #[default]
    pub reward_value: i32,
    pub reward_service_id: Option<u64>,
    pub reward_label: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Shop>,
    #[belongs_to(foreign_key = "reward_service_id")]
    pub reward_service: BelongsTo<Option<Service>>,
}

#[model]
pub struct LoyaltyStamp {
    pub id: u64,
    pub shop_id: u64,
    pub customer_id: u64,
    pub order_id: Option<u64>,
    pub stamps_delta: i32,
    pub reward_voucher_id: Option<u64>,
    pub created_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Shop>,
}

#[model]
pub struct LoyaltyStampReward {
    pub id: u64,
    pub shop_id: u64,
    pub stamp_id: u64,
    pub stamp_number: i32,
    pub voucher_id: u64,
    pub created_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Shop>,
}
