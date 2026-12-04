use std::collections::HashMap;

use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use crate::models::{PickupZone, Service, Voucher, VoucherType};
use crate::support::format::add_days;

pub const MAX_QTY_PER_SERVICE: i32 = 20;
pub const MAX_PAIRS: usize = 30;
pub const MAX_SERVICES_PER_PAIR: usize = 10;
pub const PICKUP_MIN_DAYS: i32 = 1;
pub const PICKUP_MAX_DAYS: i32 = 14;
pub const PICKUP_SLOTS: &[&str] = &["09:00-12:00", "12:00-15:00", "15:00-18:00"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemServiceSnapshot {
    pub service_id: u64,
    pub name: String,
    pub price: i32,
    pub est_days: i32,
}

#[derive(Clone, Debug)]
pub struct PairInput {
    pub service_ids: Vec<u64>,
    pub condition_note: Option<String>,
}

#[derive(Clone, Debug)]
pub struct PricedPair {
    pub services: Vec<ItemServiceSnapshot>,
    pub price: i32,
    pub condition_note: Option<String>,
}

#[derive(Clone, Debug)]
pub struct PricedOrder {
    pub items: Vec<PricedPair>,
    pub subtotal: i32,
    pub est_days: i32,
}

pub fn price_pairs(catalog: &[Service], raw_pairs: &[PairInput]) -> Result<PricedOrder, String> {
    if raw_pairs.is_empty() {
        return Err("Pilih minimal satu layanan.".to_owned());
    }
    if raw_pairs.len() > MAX_PAIRS {
        return Err(format!(
            "Maksimal {MAX_PAIRS} pasang per order. Untuk lebih, chat toko."
        ));
    }

    let by_id: HashMap<u64, &Service> = catalog.iter().map(|s| (s.id, s)).collect();
    let mut items = Vec::with_capacity(raw_pairs.len());
    let mut subtotal: i32 = 0;
    let mut max_days: i32 = 0;

    for (idx, raw) in raw_pairs.iter().enumerate() {
        let mut unique_ids = Vec::new();
        for &id in &raw.service_ids {
            if !unique_ids.contains(&id) {
                unique_ids.push(id);
            }
        }
        if unique_ids.is_empty() {
            return Err(format!("Pilih minimal satu layanan untuk pasang {}.", idx + 1));
        }
        if unique_ids.len() > MAX_SERVICES_PER_PAIR {
            return Err(format!("Maksimal {MAX_SERVICES_PER_PAIR} layanan per pasang."));
        }

        let mut svcs = Vec::with_capacity(unique_ids.len());
        let mut pair_price = 0;
        for id in unique_ids {
            let Some(service) = by_id.get(&id) else {
                return Err("Ada layanan yang sudah tidak tersedia. Muat ulang halaman.".to_owned());
            };
            pair_price += service.price;
            max_days = max_days.max(service.est_days);
            svcs.push(ItemServiceSnapshot {
                service_id: service.id,
                name: service.name.clone(),
                price: service.price,
                est_days: service.est_days,
            });
        }

        let condition_note = raw
            .condition_note
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| {
                if s.chars().count() > 255 {
                    Err(format!("Catatan kondisi pasang {} maksimal 255 karakter.", idx + 1))
                } else {
                    Ok(s.to_owned())
                }
            })
            .transpose()?;

        subtotal += pair_price;
        items.push(PricedPair {
            services: svcs,
            price: pair_price,
            condition_note,
        });
    }

    Ok(PricedOrder {
        items,
        subtotal,
        est_days: max_days,
    })
}

pub fn price_service_quantities(catalog: &[Service], picks: &[(u64, i32)]) -> Result<PricedOrder, String> {
    let mut raw_pairs = Vec::new();
    for &(service_id, qty) in picks {
        if !(0..=MAX_QTY_PER_SERVICE).contains(&qty) {
            return Err(format!("Jumlah per layanan 1–{MAX_QTY_PER_SERVICE} pasang."));
        }
        for _ in 0..qty {
            raw_pairs.push(PairInput {
                service_ids: vec![service_id],
                condition_note: None,
            });
        }
    }
    price_pairs(catalog, &raw_pairs)
}

pub fn order_total(subtotal: i32, pickup_fee: i32, storage_fee: i32, discount: i32) -> i32 {
    (subtotal - discount).max(0) + pickup_fee + storage_fee
}

pub fn slot_label(slot: &str) -> String {
    slot.replace(":00", ".00").replace('-', "–")
}

pub fn is_valid_pickup_date(date: Date, today: Date) -> bool {
    let min = add_days(today, PICKUP_MIN_DAYS);
    let max = add_days(today, PICKUP_MAX_DAYS);
    date >= min && date <= max
}

pub fn find_active_zone(zones: &[PickupZone], zone_id: u64) -> Option<&PickupZone> {
    zones.iter().find(|z| z.id == zone_id && z.active)
}

pub fn compute_voucher_discount(voucher: &Voucher, subtotal: i32) -> i32 {
    let raw = match voucher.kind {
        VoucherType::Persen => ((i64::from(subtotal) * i64::from(voucher.value)) / 100) as i32,
        VoucherType::Nominal => voucher.value,
    };
    raw.max(0).min(subtotal)
}
