//! Per-pair QR label payloads (PRD D4). Mirrors the Next.js `lib/qr-label.ts` formats.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedItemQr {
    pub order_code: String,
    pub pair_no: Option<i32>,
}

pub fn build_item_qr_code(order_code: &str, pair_no: i32) -> String {
    format!("{}-{pair_no}", order_code.trim().to_uppercase())
}

pub fn build_item_scan_url(origin: &str, order_code: &str, pair_no: i32) -> String {
    format!(
        "{}/scan?code={}",
        origin.trim_end_matches('/'),
        build_item_qr_code(order_code, pair_no)
    )
}

fn is_order_code(code: &str) -> bool {
    let Some((prefix, body)) = code.split_once('-') else {
        return false;
    };
    (2..=5).contains(&prefix.len())
        && prefix.bytes().all(|b| b.is_ascii_uppercase())
        && body.len() == 6
        && body.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

fn query_param(url: &str, key: &str) -> Option<String> {
    let query = url.split_once('?')?.1.split('#').next()?;
    query.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=')?;
        (k == key).then(|| v.replace("%23", "#").replace("%2D", "-").replace('+', " "))
    })
}

/// Accepts a full scan URL (`?code=` or `?item=`), `CODE-N`, `CODE#N`, or a bare order code.
pub fn parse_item_qr_payload(raw: &str) -> Option<ParsedItemQr> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let candidate = if trimmed.to_ascii_lowercase().starts_with("http://")
        || trimmed.to_ascii_lowercase().starts_with("https://")
        || trimmed.starts_with('/')
    {
        query_param(trimmed, "code").or_else(|| query_param(trimmed, "item"))?
    } else {
        trimmed.to_owned()
    };
    let normalized: String = candidate.to_uppercase().split_whitespace().collect();

    if let Some(idx) = normalized.rfind(['-', '#'])
        && is_order_code(&normalized[..idx])
    {
        let digits = &normalized[idx + 1..];
        if (1..=3).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit()) {
            let pair_no: i32 = digits.parse().ok()?;
            return (pair_no >= 1).then(|| ParsedItemQr {
                order_code: normalized[..idx].to_owned(),
                pair_no: Some(pair_no),
            });
        }
    }
    is_order_code(&normalized).then_some(ParsedItemQr {
        order_code: normalized,
        pair_no: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(code: &str, pair: Option<i32>) -> Option<ParsedItemQr> {
        Some(ParsedItemQr {
            order_code: code.to_owned(),
            pair_no: pair,
        })
    }

    #[test]
    fn builds_codes_and_urls() {
        assert_eq!(build_item_qr_code(" skl-7q4m2x ", 2), "SKL-7Q4M2X-2");
        assert_eq!(
            build_item_scan_url("https://app.janjiyan.web.id/", "SKL-7Q4M2X", 1),
            "https://app.janjiyan.web.id/scan?code=SKL-7Q4M2X-1"
        );
    }

    #[test]
    fn parses_all_supported_payloads() {
        assert_eq!(
            parse_item_qr_payload("https://app.janjiyan.web.id/scan?code=SKL-7Q4M2X-1"),
            parsed("SKL-7Q4M2X", Some(1))
        );
        assert_eq!(
            parse_item_qr_payload("/scan?item=SKL-7Q4M2X-12"),
            parsed("SKL-7Q4M2X", Some(12))
        );
        assert_eq!(parse_item_qr_payload("skl-7q4m2x#3"), parsed("SKL-7Q4M2X", Some(3)));
        assert_eq!(parse_item_qr_payload(" SKL-7Q4M2X "), parsed("SKL-7Q4M2X", None));
        assert_eq!(parse_item_qr_payload("SKL-7Q4M2X-0"), None);
        assert_eq!(parse_item_qr_payload("https://x.id/scan"), None);
        assert_eq!(parse_item_qr_payload("hello"), None);
        assert_eq!(parse_item_qr_payload(""), None);
    }
}
