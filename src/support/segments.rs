//! Automatic CRM segments (PRD E2). A customer can sit in several at once (e.g. VIP and tidur).

use std::collections::HashMap;

use laravel::time::Timestamp;
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Segment {
    Baru,
    Langganan,
    Vip,
    Tidur,
}

impl Segment {
    pub const ALL: [Self; 4] = [Self::Baru, Self::Langganan, Self::Vip, Self::Tidur];

    pub fn key(self) -> &'static str {
        match self {
            Self::Baru => "baru",
            Self::Langganan => "langganan",
            Self::Vip => "vip",
            Self::Tidur => "tidur",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Baru => "Baru",
            Self::Langganan => "Langganan",
            Self::Vip => "VIP",
            Self::Tidur => "Tidur",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.key() == raw)
    }
}

const DAY_SECS: i64 = 86_400;
pub const LANGGANAN_WINDOW_DAYS: i64 = 90;
pub const LANGGANAN_MIN_ORDERS: i64 = 3;
pub const TIDUR_AFTER_DAYS: i64 = 60;

#[derive(Clone, Debug)]
pub struct SegmentStats {
    pub id: u64,
    /// Countable orders, all time.
    pub order_count: i64,
    /// Countable orders in the last 90 days.
    pub recent_orders: i64,
    pub paid_total: i64,
    pub last_order_at: Option<Timestamp>,
}

pub fn langganan_cutoff(now: Timestamp) -> Timestamp {
    Timestamp::from_second(now.as_second() - LANGGANAN_WINDOW_DAYS * DAY_SECS).unwrap_or(now)
}

/// baru = exactly 1 order; langganan = ≥3 orders in 90 days; tidur = last order more than 60 days ago;
/// VIP = top 10% (rounded up) by paid spend among customers who spent anything, ties at the cut included.
pub fn classify_segments(rows: &[SegmentStats], now: Timestamp) -> HashMap<u64, Vec<Segment>> {
    let mut spend: Vec<i64> = rows.iter().map(|r| r.paid_total).filter(|t| *t > 0).collect();
    spend.sort_unstable_by(|a, b| b.cmp(a));
    let vip_count = spend.len().div_ceil(10);
    let vip_floor = if vip_count > 0 { spend[vip_count - 1] } else { i64::MAX };

    rows.iter()
        .map(|r| {
            let mut segs = Vec::new();
            if r.order_count == 1 {
                segs.push(Segment::Baru);
            }
            if r.recent_orders >= LANGGANAN_MIN_ORDERS {
                segs.push(Segment::Langganan);
            }
            if r.paid_total > 0 && r.paid_total >= vip_floor {
                segs.push(Segment::Vip);
            }
            if let Some(last) = r.last_order_at
                && now.as_second() - last.as_second() > TIDUR_AFTER_DAYS * DAY_SECS
            {
                segs.push(Segment::Tidur);
            }
            (r.id, segs)
        })
        .collect()
}

/// "Sepatu Putih, vip " → ["sepatu putih", "vip"]; max 10 tags of 30 chars.
pub fn parse_tags(raw: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in raw.split(',') {
        let tag: String = part
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
            .chars()
            .take(30)
            .collect();
        let tag = tag.trim().to_owned();
        if !tag.is_empty() && !out.contains(&tag) {
            out.push(tag);
        }
    }
    out.truncate(10);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;

    fn ts(days_ago: i64) -> Option<Timestamp> {
        Some(Timestamp::from_second(NOW - days_ago * DAY_SECS).unwrap())
    }

    fn row(id: u64, order_count: i64, recent_orders: i64, paid_total: i64, last_days_ago: i64) -> SegmentStats {
        SegmentStats {
            id,
            order_count,
            recent_orders,
            paid_total,
            last_order_at: ts(last_days_ago),
        }
    }

    fn segs(rows: &[SegmentStats], id: u64) -> Vec<Segment> {
        classify_segments(rows, Timestamp::from_second(NOW).unwrap())
            .remove(&id)
            .unwrap()
    }

    #[test]
    fn baru_is_exactly_one_order() {
        let rows = [row(1, 1, 1, 0, 5), row(2, 2, 2, 0, 5)];
        assert!(segs(&rows, 1).contains(&Segment::Baru));
        assert!(!segs(&rows, 2).contains(&Segment::Baru));
    }

    #[test]
    fn langganan_needs_three_orders_in_ninety_days() {
        let rows = [row(1, 5, 3, 0, 5), row(2, 9, 2, 0, 5)];
        assert!(segs(&rows, 1).contains(&Segment::Langganan));
        assert!(!segs(&rows, 2).contains(&Segment::Langganan));
    }

    #[test]
    fn tidur_after_more_than_sixty_days() {
        let rows = [row(1, 2, 0, 0, 61), row(2, 2, 0, 0, 60), row(3, 0, 0, 0, 0)];
        assert!(segs(&rows, 1).contains(&Segment::Tidur));
        assert!(!segs(&rows, 2).contains(&Segment::Tidur));
        let mut never = rows[2].clone();
        never.last_order_at = None;
        assert!(segs(&[never], 3).is_empty());
    }

    #[test]
    fn vip_is_top_ten_percent_of_spenders_with_ties() {
        // 11 spenders → top 2 (rounded up); a tie at the cut is included; zero spend never VIP.
        let mut rows: Vec<SegmentStats> = (1..=9).map(|i| row(i, 1, 1, 10_000 * i as i64, 5)).collect();
        rows.push(row(10, 1, 1, 500_000, 5));
        rows.push(row(11, 1, 1, 90_000, 5)); // ties with id 9
        rows.push(row(12, 1, 1, 0, 5));
        assert!(segs(&rows, 10).contains(&Segment::Vip));
        assert!(segs(&rows, 9).contains(&Segment::Vip));
        assert!(segs(&rows, 11).contains(&Segment::Vip));
        assert!(!segs(&rows, 8).contains(&Segment::Vip));
        assert!(!segs(&rows, 12).contains(&Segment::Vip));
    }

    #[test]
    fn tags_are_trimmed_lowercased_and_unique() {
        assert_eq!(parse_tags(" Sepatu  Putih, vip ,VIP,,"), vec!["sepatu putih", "vip"]);
        assert_eq!(parse_tags(&"a,".repeat(5)).len(), 1);
        assert_eq!(
            parse_tags(&(0..15).map(|i| i.to_string()).collect::<Vec<_>>().join(",")).len(),
            10
        );
    }
}
