use laravel::str;

/// Safe alphabet excluding look-alike characters (`0/O`, `1/I/L`).
pub const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";

pub fn new_order_code(prefix: &str) -> String {
    let normalized = if is_valid_prefix(prefix) { prefix } else { "JJY" };
    let mut suffix = String::with_capacity(6);
    // Reject values >= 248 (8 * 31) so every symbol has uniform probability.
    while suffix.len() < 6 {
        let bytes = str::uuid().into_bytes();
        for (idx, &byte) in bytes.iter().enumerate() {
            // Skip RFC 4122 version (byte 6) and variant (byte 8) metadata bytes.
            if idx == 6 || idx == 8 {
                continue;
            }
            if byte < 248 {
                suffix.push(CODE_ALPHABET[(byte % 31) as usize] as char);
                if suffix.len() == 6 {
                    break;
                }
            }
        }
    }
    format!("{normalized}-{suffix}")
}

/// Generate a 22-character random tracking token (~131 bits of OS-CSPRNG entropy).
pub fn new_track_token() -> String {
    str::random(22)
}

pub fn is_valid_prefix(prefix: &str) -> bool {
    (2..=5).contains(&prefix.len()) && prefix.bytes().all(|b| b.is_ascii_uppercase())
}

pub fn is_valid_order_code(code: &str) -> bool {
    let Some((prefix, suffix)) = code.split_once('-') else {
        return false;
    };
    is_valid_prefix(prefix) && suffix.len() == 6 && suffix.bytes().all(|b| CODE_ALPHABET.contains(&b))
}

pub fn is_valid_track_token(token: &str) -> bool {
    (22..=32).contains(&token.len())
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
