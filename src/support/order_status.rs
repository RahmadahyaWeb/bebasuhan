use std::collections::{HashMap, HashSet};

use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::models::StatusStage;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum OrderStatus {
    MenungguKonfirmasi,
    Diterima,
    Dicuci,
    Dikeringkan,
    Qc,
    SiapDiambil,
    Diantar,
    Selesai,
    Ditolak,
    Batal,
}

impl OrderStatus {
    pub fn key(self) -> &'static str {
        match self {
            Self::MenungguKonfirmasi => "menunggu_konfirmasi",
            Self::Diterima => "diterima",
            Self::Dicuci => "dicuci",
            Self::Dikeringkan => "dikeringkan",
            Self::Qc => "qc",
            Self::SiapDiambil => "siap_diambil",
            Self::Diantar => "diantar",
            Self::Selesai => "selesai",
            Self::Ditolak => "ditolak",
            Self::Batal => "batal",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "menunggu_konfirmasi" => Some(Self::MenungguKonfirmasi),
            "diterima" => Some(Self::Diterima),
            "dicuci" => Some(Self::Dicuci),
            "dikeringkan" => Some(Self::Dikeringkan),
            "qc" => Some(Self::Qc),
            "siap_diambil" => Some(Self::SiapDiambil),
            "diantar" => Some(Self::Diantar),
            "selesai" => Some(Self::Selesai),
            "ditolak" => Some(Self::Ditolak),
            "batal" => Some(Self::Batal),
            _ => None,
        }
    }

    pub fn default_label(self) -> &'static str {
        match self {
            Self::MenungguKonfirmasi => "Menunggu konfirmasi",
            Self::Diterima => "Diterima",
            Self::Dicuci => "Dicuci",
            Self::Dikeringkan => "Dikeringkan",
            Self::Qc => "Cek kualitas",
            Self::SiapDiambil => "Siap diambil",
            Self::Diantar => "Diantar",
            Self::Selesai => "Selesai",
            Self::Ditolak => "Ditolak",
            Self::Batal => "Batal",
        }
    }

    pub fn is_closed(self) -> bool {
        matches!(self, Self::Selesai | Self::Ditolak | Self::Batal)
    }

    pub fn is_middle(self) -> bool {
        matches!(self, Self::Dicuci | Self::Dikeringkan | Self::Qc)
    }

    pub fn badge_tone(self) -> &'static str {
        match self {
            Self::MenungguKonfirmasi => "pending",
            Self::Selesai => "done",
            Self::Ditolak | Self::Batal => "destructive",
            _ => "active",
        }
    }
}

pub const ALL_STATUSES: &[OrderStatus] = &[
    OrderStatus::MenungguKonfirmasi,
    OrderStatus::Diterima,
    OrderStatus::Dicuci,
    OrderStatus::Dikeringkan,
    OrderStatus::Qc,
    OrderStatus::SiapDiambil,
    OrderStatus::Diantar,
    OrderStatus::Selesai,
    OrderStatus::Ditolak,
    OrderStatus::Batal,
];

pub const MIDDLE_STAGES: &[OrderStatus] = &[OrderStatus::Dicuci, OrderStatus::Dikeringkan, OrderStatus::Qc];

pub const PIPELINE_STAGES: &[OrderStatus] = &[
    OrderStatus::Diterima,
    OrderStatus::Dicuci,
    OrderStatus::Dikeringkan,
    OrderStatus::Qc,
    OrderStatus::SiapDiambil,
    OrderStatus::Diantar,
    OrderStatus::Selesai,
];

pub const ACTIVE_STATUSES: &[OrderStatus] = &[
    OrderStatus::Diterima,
    OrderStatus::Dicuci,
    OrderStatus::Dikeringkan,
    OrderStatus::Qc,
    OrderStatus::SiapDiambil,
    OrderStatus::Diantar,
];

pub const CLOSED_STATUSES: &[OrderStatus] = &[OrderStatus::Selesai, OrderStatus::Ditolak, OrderStatus::Batal];

#[derive(Clone, Debug, Serialize)]
pub struct ResolvedStage {
    pub key: OrderStatus,
    pub key_str: &'static str,
    pub label: String,
    pub default_label: &'static str,
    pub active: bool,
}

pub fn resolve_stages(overrides: &[StatusStage]) -> Vec<ResolvedStage> {
    let mut by_key: HashMap<OrderStatus, &StatusStage> = HashMap::new();
    for item in overrides {
        if let Some(status) = OrderStatus::parse(&item.stage_key)
            && status.is_middle()
        {
            by_key.insert(status, item);
        }
    }

    ALL_STATUSES
        .iter()
        .copied()
        .map(|key| {
            let override_row = by_key.get(&key).copied();
            let label = override_row
                .and_then(|r| r.label.as_deref())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| key.default_label())
                .to_owned();
            let active = override_row.is_none_or(|r| r.active);
            ResolvedStage {
                key,
                key_str: key.key(),
                label,
                default_label: key.default_label(),
                active,
            }
        })
        .collect()
}

pub async fn load_shop_stages(shop_id: u64) -> laravel::Result<Vec<ResolvedStage>> {
    let overrides = StatusStage::query()
        .filter(StatusStage::shop_id.eq(shop_id))
        .get()
        .await?;
    Ok(resolve_stages(&overrides))
}

pub fn label_of(stages: &[ResolvedStage], status: OrderStatus) -> String {
    stages
        .iter()
        .find(|s| s.key == status)
        .map(|s| s.label.clone())
        .unwrap_or_else(|| status.default_label().to_owned())
}

pub fn status_options(stages: &[ResolvedStage], current: OrderStatus) -> Vec<ResolvedStage> {
    if current.is_closed() || current == OrderStatus::MenungguKonfirmasi {
        return Vec::new();
    }
    let active_keys: HashSet<OrderStatus> = stages.iter().filter(|s| s.active).map(|s| s.key).collect();

    PIPELINE_STAGES
        .iter()
        .copied()
        .chain(std::iter::once(OrderStatus::Batal))
        .filter(|k| *k != current && active_keys.contains(k))
        .filter_map(|k| stages.iter().find(|s| s.key == k).cloned())
        .collect()
}

pub fn bulk_status_options(stages: &[ResolvedStage]) -> Vec<ResolvedStage> {
    let active_keys: HashSet<OrderStatus> = stages.iter().filter(|s| s.active).map(|s| s.key).collect();

    PIPELINE_STAGES
        .iter()
        .copied()
        .chain(std::iter::once(OrderStatus::Batal))
        .filter(|k| active_keys.contains(k))
        .filter_map(|k| stages.iter().find(|s| s.key == k).cloned())
        .collect()
}

pub fn next_stage_for(stages: &[ResolvedStage], current: OrderStatus, is_pickup: bool) -> Option<ResolvedStage> {
    if current.is_closed() || current == OrderStatus::MenungguKonfirmasi {
        return None;
    }
    let idx = PIPELINE_STAGES.iter().position(|s| *s == current)?;
    for &candidate in &PIPELINE_STAGES[idx + 1..] {
        if !is_pickup && candidate == OrderStatus::Diantar {
            continue;
        }
        if let Some(stage) = stages.iter().find(|s| s.key == candidate && s.active) {
            return Some(stage.clone());
        }
    }
    None
}
