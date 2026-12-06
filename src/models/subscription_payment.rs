use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{ProPeriod, Shop};
use crate::support::tenant::ShopScope;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum InvoiceStatus {
    MenungguBayar,
    MenungguVerifikasi,
    Aktif,
    Ditolak,
    Kedaluwarsa,
}

impl InvoiceStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::MenungguBayar => "Menunggu bayar",
            Self::MenungguVerifikasi => "Bukti sedang dicek",
            Self::Aktif => "Lunas, Pro aktif",
            Self::Ditolak => "Ditolak",
            Self::Kedaluwarsa => "Kedaluwarsa",
        }
    }
}

/// Pro subscription invoice (PRD F1). Prices are copied in at creation so later price changes never alter it.
#[model]
pub struct SubscriptionPayment {
    pub id: u64,
    pub shop_id: u64,
    pub number: String,
    pub period: ProPeriod,
    pub branch_count: i32,
    pub unit_price: i32,
    pub total: i32,
    #[default]
    pub status: InvoiceStatus,
    pub proof_path: Option<String>,
    pub proof_uploaded_at: Option<Timestamp>,
    pub reject_reason: Option<String>,
    pub expires_at: Timestamp,
    pub created_by: Option<u64>,
    pub verified_by: Option<u64>,
    pub verified_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Shop>,
}

impl SubscriptionPayment {
    pub fn for_shop(scope: &ShopScope) -> laravel::db::Builder<Self> {
        Self::query().filter(Self::shop_id.eq(scope.shop_id))
    }

    /// An unpaid invoice past its expiry is closed even before the expiry job marks it.
    pub fn effective_status(&self, now: Timestamp) -> InvoiceStatus {
        if self.status == InvoiceStatus::MenungguBayar && self.expires_at <= now {
            InvoiceStatus::Kedaluwarsa
        } else {
            self.status
        }
    }
}
