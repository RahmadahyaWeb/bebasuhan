//! Pure stamp-card rules shared by the builder, public cards and the award transaction (PRD E5).

use crate::models::AfterFullMode;

/// Result of adding `earned` stamps to a card that holds `balance` stamps.
#[derive(Debug, PartialEq, Eq)]
pub struct StampWalk {
    /// New balance minus old balance (negative after a reset).
    pub delta: i32,
    /// Milestone slots crossed, in the order they were reached (a slot repeats on a new card).
    pub hit_slots: Vec<i32>,
}

/// Walks the card one stamp at a time.
/// - `auto_reset_carry`: a full card starts over at 0 and the rest of the stamps carry onto the new card.
/// - `auto_reset`: a full card starts over at 0 and the rest of this order's stamps are dropped.
/// - `stop`: the card stays full until the owner resets it by hand.
pub fn walk_stamps(balance: i32, earned: i32, target: i32, mode: AfterFullMode, milestone_slots: &[i32]) -> StampWalk {
    let mut cursor = balance.max(0);
    let mut hit_slots = Vec::new();

    for _ in 0..earned {
        if cursor >= target {
            match mode {
                AfterFullMode::Stop => break,
                AfterFullMode::AutoReset => {
                    cursor = 0;
                    break;
                }
                AfterFullMode::AutoResetCarry => cursor = 0,
            }
        }
        cursor += 1;
        if milestone_slots.contains(&cursor) {
            hit_slots.push(cursor);
        }
        if cursor == target {
            match mode {
                AfterFullMode::AutoResetCarry => cursor = 0,
                AfterFullMode::AutoReset => {
                    cursor = 0;
                    break;
                }
                AfterFullMode::Stop => break,
            }
        }
    }

    StampWalk {
        delta: cursor - balance,
        hit_slots,
    }
}

pub const CARD_THEME_PRESETS: &[(&str, &str, &str)] = &[
    ("Navy & Oranye", "#173558", "#ea580c"),
    ("Hitam & Emas", "#141414", "#d97706"),
    ("Hijau & Koral", "#16423c", "#e11d48"),
    ("Kertas Krem", "#f5f0e8", "#141414"),
    ("Marun & Hangat", "#7f1d1d", "#f59e0b"),
];

fn relative_luminance(hex: &str) -> f64 {
    if !crate::support::shop_rules::is_hex_color(hex) {
        return 0.0;
    }
    let channel = |i: usize| {
        let c = f64::from(u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0)) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5)
}

fn contrast_ratio(a: &str, b: &str) -> f64 {
    let (l1, l2) = (relative_luminance(a), relative_luminance(b));
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

pub fn best_text_on(bg: &str) -> &'static str {
    if contrast_ratio(bg, "#ffffff") >= contrast_ratio(bg, "#141414") {
        "#ffffff"
    } else {
        "#141414"
    }
}

pub fn is_light_color(bg: &str) -> bool {
    relative_luminance(bg) > 0.45
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carry_mode_starts_a_new_card_and_keeps_the_rest() {
        let w = walk_stamps(8, 4, 10, AfterFullMode::AutoResetCarry, &[5, 10]);
        assert_eq!(
            w,
            StampWalk {
                delta: 2 - 8,
                hit_slots: vec![10]
            }
        );
        // Crossing a milestone twice on two cards hits it twice.
        let w = walk_stamps(4, 12, 10, AfterFullMode::AutoResetCarry, &[5, 10]);
        assert_eq!(w.hit_slots, vec![5, 10, 5]);
        assert_eq!(w.delta, 6 - 4);
    }

    #[test]
    fn reset_mode_drops_the_rest_of_the_order() {
        let w = walk_stamps(8, 4, 10, AfterFullMode::AutoReset, &[5, 10]);
        assert_eq!(
            w,
            StampWalk {
                delta: -8,
                hit_slots: vec![10]
            }
        );
    }

    #[test]
    fn stop_mode_stays_full_until_manual_reset() {
        let w = walk_stamps(8, 4, 10, AfterFullMode::Stop, &[10]);
        assert_eq!(
            w,
            StampWalk {
                delta: 2,
                hit_slots: vec![10]
            }
        );
        let w = walk_stamps(10, 3, 10, AfterFullMode::Stop, &[10]);
        assert_eq!(
            w,
            StampWalk {
                delta: 0,
                hit_slots: vec![]
            }
        );
    }

    #[test]
    fn text_colour_follows_background() {
        assert_eq!(best_text_on("#173558"), "#ffffff");
        assert_eq!(best_text_on("#f5f0e8"), "#141414");
    }
}
