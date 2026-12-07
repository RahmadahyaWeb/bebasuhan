use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Branch, Shop};
use crate::support::tenant::ShopScope;

pub const MAX_STANDEE_QTY: i32 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum StandeeStatus {
    Baru,
    Diproses,
    Dikirim,
    Batal,
}

pub const STANDEE_STATUSES: [StandeeStatus; 4] = [
    StandeeStatus::Baru,
    StandeeStatus::Diproses,
    StandeeStatus::Dikirim,
    StandeeStatus::Batal,
];

impl StandeeStatus {
    pub fn key(self) -> &'static str {
        match self {
            Self::Baru => "baru",
            Self::Diproses => "diproses",
            Self::Dikirim => "dikirim",
            Self::Batal => "batal",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        STANDEE_STATUSES.into_iter().find(|s| s.key() == raw)
    }

    pub fn admin_label(self) -> &'static str {
        match self {
            Self::Baru => "Baru",
            Self::Diproses => "Diproses",
            Self::Dikirim => "Dikirim",
            Self::Batal => "Batal",
        }
    }

    pub fn owner_label(self) -> &'static str {
        match self {
            Self::Baru => "Terkirim ke Bebasuhan",
            Self::Diproses => "Sedang dibuat",
            Self::Dikirim => "Sudah dikirim",
            Self::Batal => "Dibatalkan",
        }
    }
}

/// Acrylic review-QR standee asked from the super-admin (PRD E7). Made, shipped and billed by hand.
#[model]
pub struct StandeeRequest {
    pub id: u64,
    pub shop_id: u64,
    pub branch_id: u64,
    pub recipient_name: String,
    pub phone: String,
    pub address: String,
    pub quantity: i32,
    #[default]
    pub free_quantity: i32,
    #[default]
    pub status: StandeeStatus,
    pub admin_note: Option<String>,
    pub created_by: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Shop>,
    #[belongs_to]
    pub branch: BelongsTo<Branch>,
}

impl StandeeRequest {
    pub fn for_shop(scope: &ShopScope) -> laravel::db::Builder<Self> {
        Self::query().filter(Self::shop_id.eq(scope.shop_id))
    }
}
