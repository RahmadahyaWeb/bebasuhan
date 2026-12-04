use laravel::http::client::{Client, reqwest};
use laravel::time::ToSpan;

const ALLOWED_MAPS_HOSTS: &[&str] = &["maps.app.goo.gl", "goo.gl"];

pub fn is_place_id(s: &str) -> bool {
    let rest = if let Some(r) = s.strip_prefix("ChIJ") {
        r
    } else if let Some(r) = s.strip_prefix("GhIJ") {
        r
    } else if let Some(r) = s.strip_prefix("Ei") {
        r
    } else {
        return false;
    };

    rest.len() >= 10
        && rest
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Convert a Google Maps feature ID (`0x<cell>:0x<feature>`) into a base64url Place ID
/// using the 20-byte protobuf layout `0a 12 09 <u64 LE> 11 <u64 LE>`.
pub fn place_id_from_feature_id(ftid: &str) -> Option<String> {
    let (left, right) = ftid.split_once(':')?;
    let cell_hex = left.strip_prefix("0x").or_else(|| left.strip_prefix("0X"))?;
    let feat_hex = right.strip_prefix("0x").or_else(|| right.strip_prefix("0X"))?;
    if cell_hex.is_empty() || cell_hex.len() > 16 || feat_hex.is_empty() || feat_hex.len() > 16 {
        return None;
    }

    let cell = u64::from_str_radix(cell_hex, 16).ok()?;
    let feat = u64::from_str_radix(feat_hex, 16).ok()?;

    let mut buf = [0_u8; 20];
    buf[0..3].copy_from_slice(&[0x0a, 0x12, 0x09]);
    buf[3..11].copy_from_slice(&cell.to_le_bytes());
    buf[11] = 0x11;
    buf[12..20].copy_from_slice(&feat.to_le_bytes());

    Some(encode_base64url(&buf))
}

pub fn place_id_from_url(url: &str) -> Option<String> {
    let decoded = percent_decode(url);

    for marker in ["place_id:", "query_place_id=", "placeid="] {
        if let Some(pos) = decoded.find(marker) {
            let after = &decoded[pos + marker.len()..];
            let candidate: String = after
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                .collect();
            if candidate.len() >= 20 && is_place_id(&candidate) {
                return Some(candidate);
            }
        }
    }

    for marker in ["!1s", "ftid="] {
        if let Some(pos) = decoded.find(marker) {
            let after = &decoded[pos + marker.len()..];
            let candidate: String = after
                .chars()
                .take_while(|c| c.is_ascii_hexdigit() || *c == 'x' || *c == 'X' || *c == ':')
                .collect();
            if let Some(place_id) = place_id_from_feature_id(&candidate) {
                return Some(place_id);
            }
        }
    }

    None
}

/// Only allow HTTPS Google Maps hostnames so pasted links cannot trigger SSRF against arbitrary hosts.
pub fn is_maps_url(raw: &str) -> bool {
    let Some(rest) = raw.strip_prefix("https://") else {
        return false;
    };

    let (host_port, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };

    let host = host_port.split(':').next().unwrap_or_default().to_ascii_lowercase();
    if host.is_empty() {
        return false;
    }

    if ALLOWED_MAPS_HOSTS.contains(&host.as_str()) {
        return true;
    }

    if host.starts_with("maps.google.") && is_google_tld(host.trim_start_matches("maps.google.")) {
        return true;
    }

    let bare = host.strip_prefix("www.").unwrap_or(&host);
    if let Some(tld) = bare.strip_prefix("google.")
        && is_google_tld(tld)
        && path.starts_with("/maps")
    {
        return true;
    }

    false
}

fn is_google_tld(tld: &str) -> bool {
    !tld.is_empty()
        && !tld.starts_with('.')
        && !tld.ends_with('.')
        && tld.bytes().all(|b| b.is_ascii_lowercase() || b == b'.')
}

pub fn google_review_url(place_id: &str) -> String {
    format!("https://search.google.com/local/writereview?placeid={place_id}")
}

/// Follow up to 5 Google Maps redirects manually, staying strictly on Google Maps hosts.
pub async fn resolve_place_id(link: &str) -> (Option<String>, String) {
    let client = Client::new()
        .timeout(5.seconds())
        .configure_transport(|transport| transport.redirect(reqwest::redirect::Policy::none()));

    let mut url = link.to_owned();
    for _ in 0..5 {
        if let Some(found) = place_id_from_url(&url) {
            return (Some(found), url);
        }
        if !is_maps_url(&url) {
            break;
        }
        let Ok(response) = client.get(&url).await else {
            break;
        };
        let Some(next) = response.header("location") else {
            break;
        };
        url = resolve_relative_url(&url, next);
    }

    (place_id_from_url(&url), url)
}

fn resolve_relative_url(base: &str, location: &str) -> String {
    if location.starts_with("https://") || location.starts_with("http://") {
        return location.to_owned();
    }
    if let Some(scheme_end) = base.find("://") {
        let after_scheme = &base[scheme_end + 3..];
        let origin = match after_scheme.find('/') {
            Some(idx) => &base[..scheme_end + 3 + idx],
            None => base,
        };
        if location.starts_with('/') {
            return format!("{origin}{location}");
        }
        return format!("{origin}/{location}");
    }
    location.to_owned()
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }

    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn encode_base64url(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);

    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;

        out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 0x3f) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 0x3f) as usize] as char);
        }
    }

    out
}
