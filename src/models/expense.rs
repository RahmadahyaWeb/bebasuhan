use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use crate::models::{Branch, Shop};
use crate::support::tenant::ShopScope;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ExpenseCategory {
    SabunBahan,
    Gaji,
    Sewa,
    Listrik,
    Lainnya,
}

impl ExpenseCategory {
    pub const ALL: [Self; 5] = [Self::SabunBahan, Self::Gaji, Self::Sewa, Self::Listrik, Self::Lainnya];

    pub fn key(self) -> &'static str {
        match self {
            Self::SabunBahan => "sabun_bahan",
            Self::Gaji => "gaji",
            Self::Sewa => "sewa",
            Self::Listrik => "listrik",
            Self::Lainnya => "lainnya",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.key() == raw)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::SabunBahan => "Sabun & bahan",
            Self::Gaji => "Gaji",
            Self::Sewa => "Sewa",
            Self::Listrik => "Listrik",
            Self::Lainnya => "Lainnya",
        }
    }
}

#[model]
pub struct Expense {
    pub id: u64,
    pub shop_id: u64,
    pub branch_id: u64,
    pub category: ExpenseCategory,
    pub amount: i32,
    pub expense_date: Date,
    pub note: Option<String>,
    pub created_by: Option<u64>,
    pub created_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Shop>,
    #[belongs_to]
    pub branch: BelongsTo<Branch>,
}

impl Expense {
    pub fn for_shop(scope: &ShopScope) -> laravel::db::Builder<Self> {
        Self::query().filter(Self::shop_id.eq(scope.shop_id))
    }
}
