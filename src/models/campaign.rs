use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Customer, Shop};
use crate::support::tenant::ShopScope;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum CampaignKind {
    Manual,
    CuciUlang,
    AjakanBalik,
    UlangTahun,
}

impl CampaignKind {
    pub const AUTO: [Self; 3] = [Self::CuciUlang, Self::AjakanBalik, Self::UlangTahun];

    pub fn key(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::CuciUlang => "cuci_ulang",
            Self::AjakanBalik => "ajakan_balik",
            Self::UlangTahun => "ulang_tahun",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        [Self::Manual, Self::CuciUlang, Self::AjakanBalik, Self::UlangTahun]
            .into_iter()
            .find(|k| k.key() == raw)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Manual => "Manual",
            Self::CuciUlang => "Pengingat cuci ulang",
            Self::AjakanBalik => "Ajakan balik",
            Self::UlangTahun => "Ulang tahun",
        }
    }
}

#[model]
pub struct Campaign {
    pub id: u64,
    pub shop_id: u64,
    pub name: String,
    pub kind: CampaignKind,
    pub target_segment: Option<String>,
    pub target_tag: Option<String>,
    pub message_template: String,
    pub voucher_id: Option<u64>,
    pub trigger_days: Option<i32>,
    #[default]
    pub active: bool,
    pub created_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Shop>,
}

impl Campaign {
    pub fn for_shop(scope: &ShopScope) -> laravel::db::Builder<Self> {
        Self::query().filter(Self::shop_id.eq(scope.shop_id))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum QueueStatus {
    Menunggu,
    Terkirim,
    Dilewati,
}

#[model(table = "campaign_queue")]
pub struct CampaignQueueEntry {
    pub id: u64,
    pub shop_id: u64,
    pub campaign_id: u64,
    pub customer_id: u64,
    pub message: String,
    #[default]
    pub status: QueueStatus,
    #[default]
    pub dedupe_key: String,
    pub sent_at: Option<Timestamp>,
    pub sent_by: Option<u64>,
    pub created_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Shop>,
    #[belongs_to]
    pub campaign: BelongsTo<Campaign>,
    #[belongs_to]
    pub customer: BelongsTo<Customer>,
}

impl CampaignQueueEntry {
    pub fn for_shop(scope: &ShopScope) -> laravel::db::Builder<Self> {
        Self::query().filter(Self::shop_id.eq(scope.shop_id))
    }
}
