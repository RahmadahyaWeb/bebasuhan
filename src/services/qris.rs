use image::imageops::FilterType;

const BROKEN_MSG: &str = "Kode QRIS tidak terbaca utuh. Salin ulang teksnya atau upload foto QRIS yang lebih jelas.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TlvEntry {
    pub tag: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QrisInfo {
    pub qris: String,
    pub merchant_name: String,
    pub merchant_city: String,
}

/// EMVCo MPM CRC16-CCITT (poly 0x1021, init 0xFFFF) over everything up to and including `"6304"`.
pub fn crc16(input: &str) -> String {
    let mut crc: u16 = 0xFFFF;
    for byte in input.as_bytes() {
        crc ^= u16::from(*byte) << 8;
        for _ in 0..8 {
            crc = if (crc & 0x8000) != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    format!("{crc:04X}")
}

pub fn parse_tlv(s: &str) -> Option<Vec<TlvEntry>> {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;

    while i < bytes.len() {
        if i + 4 > bytes.len() {
            return None;
        }
        let tag = std::str::from_utf8(&bytes[i..i + 2]).ok()?;
        let len_str = std::str::from_utf8(&bytes[i + 2..i + 4]).ok()?;
        if !tag.bytes().all(|b| b.is_ascii_digit()) || !len_str.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let len = len_str.parse::<usize>().ok()?;
        let start = i + 4;
        let end = start + len;
        if end > bytes.len() {
            return None;
        }
        let value = std::str::from_utf8(&bytes[start..end]).ok()?;
        out.push(TlvEntry {
            tag: tag.to_owned(),
            value: value.to_owned(),
        });
        i = end;
    }

    Some(out)
}

pub fn check_static_qris(input: &str) -> Result<QrisInfo, &'static str> {
    // Spaces inside merchant names are significant; strip only line breaks and outer whitespace.
    let qris: String = input.trim().chars().filter(|c| *c != '\r' && *c != '\n').collect();

    if !qris.starts_with("000201") {
        return Err("Ini bukan kode QRIS. Kode QRIS diawali 000201.");
    }

    let tlv = parse_tlv(&qris).ok_or(BROKEN_MSG)?;
    let last = tlv.last().ok_or(BROKEN_MSG)?;
    if last.tag != "63" || last.value.len() != 4 {
        return Err(BROKEN_MSG);
    }

    let expected_crc = crc16(&qris[..qris.len() - 4]);
    if expected_crc != last.value.to_ascii_uppercase() {
        return Err(BROKEN_MSG);
    }

    let find_tag = |target: &str| -> Option<&str> {
        tlv.iter()
            .find(|entry| entry.tag == target)
            .map(|entry| entry.value.as_str())
    };

    match find_tag("01") {
        Some("12") => {
            return Err("Ini QRIS dinamis (sekali pakai). Pakai QRIS statis toko yang dicetak di meja kasir.");
        }
        Some("11") => {}
        _ => return Err(BROKEN_MSG),
    }

    if find_tag("58") != Some("ID") || find_tag("53") != Some("360") {
        return Err("QRIS ini bukan QRIS rupiah Indonesia.");
    }

    let merchant_name = find_tag("59").filter(|name| !name.is_empty()).ok_or(BROKEN_MSG)?;
    let merchant_city = find_tag("60").unwrap_or("");

    Ok(QrisInfo {
        qris,
        merchant_name: merchant_name.to_owned(),
        merchant_city: merchant_city.to_owned(),
    })
}

#[derive(Debug, thiserror::Error)]
#[error("invalid QR image")]
pub struct QrImageError;

/// Decode the first QR code found in an uploaded image buffer.
/// Tries full resolution first, then downscaled copies because camera photos of printed QR codes
/// often decode more reliably when downscaled.
pub fn decode_qr_image(bytes: &[u8]) -> Result<Option<String>, QrImageError> {
    let img = image::load_from_memory(bytes).map_err(|_| QrImageError)?;

    for target_width in [None, Some(1000_u32), Some(600_u32)] {
        let gray = match target_width {
            Some(max_w) if img.width() > max_w => {
                let scaled_h = ((img.height() as u64 * max_w as u64) / img.width() as u64).max(1) as u32;
                img.resize_exact(max_w, scaled_h, FilterType::Triangle).into_luma8()
            }
            _ => img.to_luma8(),
        };

        let mut prepared = rqrr::PreparedImage::prepare(gray);
        for grid in prepared.detect_grids() {
            if let Ok((_meta, content)) = grid.decode() {
                return Ok(Some(content));
            }
        }
    }

    Ok(None)
}
