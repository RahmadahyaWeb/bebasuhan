use std::fmt::Write as _;
use std::io::Cursor;

use image::imageops::FilterType;
use image::{GrayImage, ImageFormat, Luma};
use qrcode::render::svg;
use qrcode::{Color as QrColor, EcLevel, QrCode};

const BROKEN_MSG: &str = "Kode QRIS tidak terbaca utuh. Salin ulang teksnya atau upload foto QRIS yang lebih jelas.";
const MAX_QRIS_AMOUNT: i64 = 9_999_999_999_999;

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DynamicQris {
    pub qris: String,
    pub merchant_name: String,
    pub merchant_city: String,
    pub amount: i64,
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

fn format_tlv(tag: &str, value: &str) -> String {
    format!("{tag}{:02}{value}", value.len())
}

/// Convert a validated static QRIS payload into a dynamic QRIS with an embedded whole-rupiah amount
/// (`qris-dinamis`: tag `01` `11` -> `12`, insert tag `54` before tag `58`, recompute CRC16 tag `63`).
pub fn to_dynamic_qris(static_qris: &str, amount: i64) -> Result<DynamicQris, &'static str> {
    if amount <= 0 || amount > MAX_QRIS_AMOUNT {
        return Err("Nominal QRIS harus bilangan bulat lebih dari 0.");
    }

    let checked = check_static_qris(static_qris)?;
    let tlv = parse_tlv(&checked.qris).ok_or(BROKEN_MSG)?;

    let amount_str = amount.to_string();
    let mut body = String::with_capacity(checked.qris.len() + 16);
    let mut inserted_amount = false;

    for entry in tlv {
        if entry.tag == "63" || entry.tag == "54" {
            continue;
        }
        if entry.tag == "01" {
            body.push_str(&format_tlv("01", "12"));
            continue;
        }
        if entry.tag == "58" && !inserted_amount {
            body.push_str(&format_tlv("54", &amount_str));
            inserted_amount = true;
        }
        body.push_str(&format_tlv(&entry.tag, &entry.value));
    }

    if !inserted_amount {
        return Err(BROKEN_MSG);
    }

    body.push_str("6304");
    let crc = crc16(&body);
    body.push_str(&crc);

    Ok(DynamicQris {
        qris: body,
        merchant_name: checked.merchant_name,
        merchant_city: checked.merchant_city,
        amount,
    })
}

pub fn render_qr_png_bytes(payload: &str, target_px: u32) -> Result<Vec<u8>, QrImageError> {
    let code = QrCode::with_error_correction_level(payload.as_bytes(), EcLevel::M).map_err(|_| QrImageError)?;
    let modules = code.width() as u32;
    let quiet = 4_u32;
    let total_modules = modules + quiet * 2;
    let scale = (target_px / total_modules).max(4);
    let side = total_modules * scale;

    let mut img = GrayImage::from_pixel(side, side, Luma([255]));
    for y in 0..modules {
        for x in 0..modules {
            if code[(x as usize, y as usize)] == QrColor::Dark {
                for dy in 0..scale {
                    for dx in 0..scale {
                        img.put_pixel((x + quiet) * scale + dx, (y + quiet) * scale + dy, Luma([0]));
                    }
                }
            }
        }
    }

    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, ImageFormat::Png).map_err(|_| QrImageError)?;
    Ok(out.into_inner())
}

pub fn render_qr_png_data_url(payload: &str) -> Result<String, QrImageError> {
    let png = render_qr_png_bytes(payload, 512)?;
    Ok(format!("data:image/png;base64,{}", encode_base64(&png)))
}

pub fn render_qr_svg(payload: &str, size_px: u32) -> Result<String, QrImageError> {
    let code = QrCode::with_error_correction_level(payload.as_bytes(), EcLevel::M).map_err(|_| QrImageError)?;
    let rendered = code
        .render()
        .min_dimensions(size_px, size_px)
        .quiet_zone(true)
        .dark_color(svg::Color("#000000"))
        .light_color(svg::Color("#ffffff"))
        .build();
    Ok(rendered)
}

fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(*chunk.get(1).unwrap_or(&0));
        let b2 = u32::from(*chunk.get(2).unwrap_or(&0));
        let triple = (b0 << 16) | (b1 << 8) | b2;

        let _ = out.write_char(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        let _ = out.write_char(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            let _ = out.write_char(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            let _ = out.write_char(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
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
