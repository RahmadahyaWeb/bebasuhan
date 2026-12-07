use crate::support::host::{RESERVED_SLUGS, is_valid_slug};

pub const MIN_ACCENT_CONTRAST: f64 = 4.5;

pub const TIMEZONES: &[(&str, &str)] = &[
    ("Asia/Jakarta", "WIB (Asia/Jakarta)"),
    ("Asia/Makassar", "WITA (Asia/Makassar)"),
    ("Asia/Jayapura", "WIT (Asia/Jayapura)"),
];

pub const SAMPLE_SERVICES: &[(&str, i32, i32)] = &[
    ("Regular Clean", 30_000, 3),
    ("Deep Clean", 40_000, 4),
    ("Unyellowing", 60_000, 5),
    ("Repaint", 150_000, 7),
];

pub fn is_supported_timezone(tz: &str) -> bool {
    TIMEZONES.iter().any(|(value, _)| *value == tz)
}

pub fn slug_error(slug: &str) -> Option<&'static str> {
    if slug.len() < 3 {
        return Some("Minimal 3 karakter.");
    }
    if !is_valid_slug(slug) {
        return Some("Pakai huruf kecil, angka, dan tanda hubung. Tidak boleh diawali atau diakhiri tanda hubung.");
    }
    if RESERVED_SLUGS.contains(&slug) {
        return Some("Nama ini dipakai sistem. Pilih yang lain.");
    }
    None
}

pub fn is_hex_color(hex: &str) -> bool {
    let bytes = hex.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(|b| b.is_ascii_hexdigit())
}

/// WCAG relative luminance contrast of `#rrggbb` against `#ffffff`.
pub fn contrast_with_white(hex: &str) -> Option<f64> {
    if !is_hex_color(hex) {
        return None;
    }

    let channel = |offset: usize| -> Option<f64> {
        let v = u8::from_str_radix(&hex[offset..offset + 2], 16).ok()? as f64 / 255.0;
        Some(if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        })
    };

    let r = channel(1)?;
    let g = channel(3)?;
    let b = channel(5)?;
    let luminance = 0.2126 * r + 0.7152 * g + 0.0722 * b;

    Some(1.05 / (luminance + 0.05))
}

pub fn accent_error(hex: &str) -> Option<&'static str> {
    if !is_hex_color(hex) {
        return Some("Pilih warna yang valid.");
    }
    match contrast_with_white(hex) {
        Some(ratio) if ratio >= MIN_ACCENT_CONTRAST => None,
        _ => Some("Warna terlalu terang. Tulisan putih di atasnya susah dibaca. Pilih yang lebih gelap."),
    }
}

/// Normalize Indonesian mobile numbers into `628xxxxxxxxx` (`wa.me` format).
pub fn normalize_whatsapp(input: &str) -> Option<String> {
    let digits: String = input.chars().filter(char::is_ascii_digit).collect();
    let normalized = if let Some(rest) = digits.strip_prefix('0') {
        format!("62{rest}")
    } else if digits.starts_with('8') {
        format!("62{digits}")
    } else {
        digits
    };

    let valid = normalized.starts_with("628") && (10..=14).contains(&normalized.len());
    valid.then_some(normalized)
}

/// Derive a 2-5 letter order code prefix from the shop name (e.g. "Soklenn" -> "SKL").
pub fn prefix_from_name(name: &str) -> String {
    let letters: Vec<char> = name
        .to_ascii_uppercase()
        .chars()
        .filter(|c| c.is_ascii_alphabetic())
        .collect();

    if letters.len() < 2 {
        return "BSH".to_owned();
    }

    let first = letters[0];
    let is_vowel = |c: char| matches!(c, 'A' | 'E' | 'I' | 'O' | 'U');
    let consonants = letters[1..].iter().copied().filter(|c| !is_vowel(*c));
    let vowels = letters[1..].iter().copied().filter(|c| is_vowel(*c));

    std::iter::once(first).chain(consonants).chain(vowels).take(3).collect()
}

pub fn is_valid_hhmm(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 5 || bytes[2] != b':' {
        return false;
    }
    let Ok(hour) = value[0..2].parse::<u8>() else {
        return false;
    };
    let Ok(min) = value[3..5].parse::<u8>() else {
        return false;
    };
    hour < 24 && min < 60
}

pub fn is_valid_order_prefix(prefix: &str) -> bool {
    (2..=5).contains(&prefix.len()) && prefix.bytes().all(|b| b.is_ascii_uppercase())
}

/// Normalize Instagram/TikTok handles (strip `@` or URL prefix, validate 1..=30 chars).
pub fn clean_social_handle(raw: &str) -> Option<String> {
    let mut s = raw.trim();
    if s.is_empty() {
        return None;
    }
    for prefix in [
        "https://instagram.com/",
        "https://www.instagram.com/",
        "http://instagram.com/",
        "https://tiktok.com/@",
        "https://www.tiktok.com/@",
        "https://tiktok.com/",
        "https://www.tiktok.com/",
    ] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest;
            break;
        }
    }
    s = s.split(['?', '/']).next().unwrap_or(s);
    s = s.trim_start_matches('@').trim();
    if s.is_empty() || s.len() > 30 {
        return None;
    }
    if !s.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_') {
        return None;
    }
    Some(s.to_owned())
}
