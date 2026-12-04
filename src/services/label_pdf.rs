//! Printable per-pair QR labels as PDF: 58 mm thermal roll (one label per page) or A4 sticker sheet (3 × 8).

use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, Str};
use qrcode::{Color, EcLevel, QrCode};
use serde::Serialize;

const MM: f32 = 72.0 / 25.4;

#[derive(Clone, Debug, Serialize)]
pub struct ItemLabel {
    pub item_id: u64,
    pub pair_no: i32,
    pub total_pairs: usize,
    pub order_code: String,
    pub item_code: String,
    pub customer_first_name: String,
    pub services_text: String,
    pub condition_note: Option<String>,
    pub scan_url: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelFormat {
    Thermal58,
    A4,
}

impl LabelFormat {
    pub fn parse(raw: Option<&str>) -> Self {
        if raw == Some("a4") { Self::A4 } else { Self::Thermal58 }
    }
}

/// Base-14 Helvetica only speaks WinAnsi; keep printable ASCII so every reader renders it.
fn pdf_text(text: &str, max_chars: usize) -> Vec<u8> {
    let ascii: String = text
        .chars()
        .map(|c| if c.is_ascii() && !c.is_ascii_control() { c } else { '?' })
        .collect();
    let mut out: String = ascii.chars().take(max_chars).collect();
    if ascii.chars().count() > max_chars {
        out.pop();
        out.push_str("...");
    }
    out.into_bytes()
}

fn text(content: &mut Content, font: Name<'_>, size: f32, x: f32, y: f32, value: &str, max_chars: usize) {
    let bytes = pdf_text(value, max_chars);
    content.begin_text();
    content.set_font(font, size);
    content.next_line(x, y);
    content.show(Str(&bytes));
    content.end_text();
}

fn draw_qr(content: &mut Content, payload: &str, x: f32, y: f32, size: f32) {
    let Ok(code) = QrCode::with_error_correction_level(payload.as_bytes(), EcLevel::M) else {
        return;
    };
    let modules = code.width();
    let quiet = 2;
    let cell = size / (modules + quiet * 2) as f32;
    content.set_fill_gray(0.0);
    for row in 0..modules {
        for col in 0..modules {
            if code[(col, row)] == Color::Dark {
                let px = x + (col + quiet) as f32 * cell;
                let py = y + size - (row + quiet + 1) as f32 * cell;
                content.rect(px, py, cell, cell);
            }
        }
    }
    content.fill_nonzero();
}

fn draw_thermal(content: &mut Content, label: &ItemLabel, shop_name: &str, width: f32, height: f32) {
    let regular = Name(b"F1");
    let bold = Name(b"F2");
    let pad = 3.0 * MM;
    let top = height - pad;
    text(content, bold, 11.0, pad, top - 10.0, &label.order_code, 16);
    let pair = format!("{}/{}", label.pair_no, label.total_pairs);
    text(
        content,
        bold,
        11.0,
        width - pad - pair.len() as f32 * 6.5,
        top - 10.0,
        &pair,
        8,
    );
    let qr = 34.0 * MM;
    draw_qr(content, &label.scan_url, (width - qr) / 2.0, top - 16.0 - qr, qr);
    let mut y = top - 22.0 - qr - 6.0;
    text(content, bold, 10.0, pad, y, &label.customer_first_name, 24);
    y -= 11.0;
    text(content, regular, 7.5, pad, y, &label.services_text, 38);
    if let Some(note) = &label.condition_note {
        y -= 9.0;
        text(content, regular, 7.0, pad, y, note, 40);
    }
    text(
        content,
        regular,
        7.0,
        pad,
        pad,
        &format!("{} - {}", label.item_code, shop_name),
        40,
    );
}

fn draw_a4_cell(content: &mut Content, label: &ItemLabel, shop_name: &str, x: f32, y: f32, w: f32, h: f32) {
    let regular = Name(b"F1");
    let bold = Name(b"F2");
    content.set_stroke_gray(0.6);
    content.set_line_width(0.5);
    content.rect(x + 2.0, y + 2.0, w - 4.0, h - 4.0);
    content.stroke();
    let qr = h - 10.0;
    draw_qr(content, &label.scan_url, x + 5.0, y + 5.0, qr);
    let tx = x + qr + 9.0;
    let top = y + h - 8.0;
    text(content, bold, 10.0, tx, top - 9.0, &label.order_code, 14);
    text(
        content,
        bold,
        9.0,
        tx,
        top - 21.0,
        &format!("{}/{}", label.pair_no, label.total_pairs),
        8,
    );
    text(content, bold, 9.0, tx, top - 33.0, &label.customer_first_name, 18);
    text(content, regular, 7.0, tx, top - 44.0, &label.services_text, 26);
    text(
        content,
        regular,
        6.5,
        tx,
        y + 8.0,
        &format!("{} - {}", label.item_code, shop_name),
        28,
    );
}

pub fn render_labels_pdf(labels: &[ItemLabel], shop_name: &str, format: LabelFormat) -> Vec<u8> {
    let mut pdf = Pdf::new();
    let catalog_id = Ref::new(1);
    let tree_id = Ref::new(2);
    let font_regular = Ref::new(3);
    let font_bold = Ref::new(4);
    let mut next = 5;

    let (page_w, page_h, per_page) = match format {
        LabelFormat::Thermal58 => (58.0 * MM, 70.0 * MM, 1),
        LabelFormat::A4 => (595.0, 842.0, 24),
    };
    let chunks: Vec<&[ItemLabel]> = if labels.is_empty() {
        vec![&[]]
    } else {
        labels.chunks(per_page).collect()
    };
    let mut page_ids = Vec::new();

    for chunk in chunks {
        let page_id = Ref::new(next);
        let content_id = Ref::new(next + 1);
        next += 2;
        page_ids.push(page_id);

        let mut content = Content::new();
        match format {
            LabelFormat::Thermal58 => {
                if let Some(label) = chunk.first() {
                    draw_thermal(&mut content, label, shop_name, page_w, page_h);
                }
            }
            LabelFormat::A4 => {
                let margin = 10.0 * MM;
                let cell_w = (page_w - margin * 2.0) / 3.0;
                let cell_h = (page_h - margin * 2.0) / 8.0;
                for (i, label) in chunk.iter().enumerate() {
                    let col = (i % 3) as f32;
                    let row = (i / 3) as f32;
                    let x = margin + col * cell_w;
                    let y = page_h - margin - (row + 1.0) * cell_h;
                    draw_a4_cell(&mut content, label, shop_name, x, y, cell_w, cell_h);
                }
            }
        }
        pdf.stream(content_id, &content.finish());

        let mut page = pdf.page(page_id);
        page.media_box(Rect::new(0.0, 0.0, page_w, page_h));
        page.parent(tree_id);
        page.contents(content_id);
        let mut resources = page.resources();
        let mut fonts = resources.fonts();
        fonts.pair(Name(b"F1"), font_regular);
        fonts.pair(Name(b"F2"), font_bold);
        fonts.finish();
        resources.finish();
        page.finish();
    }

    pdf.catalog(catalog_id).pages(tree_id);
    let count = page_ids.len() as i32;
    pdf.pages(tree_id).kids(page_ids).count(count);
    pdf.type1_font(font_regular)
        .base_font(Name(b"Helvetica"))
        .encoding_predefined(Name(b"WinAnsiEncoding"));
    pdf.type1_font(font_bold)
        .base_font(Name(b"Helvetica-Bold"))
        .encoding_predefined(Name(b"WinAnsiEncoding"));
    pdf.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn label(n: i32) -> ItemLabel {
        ItemLabel {
            item_id: n as u64,
            pair_no: n,
            total_pairs: 30,
            order_code: "SKL-7Q4M2X".into(),
            item_code: format!("SKL-7Q4M2X-{n}"),
            customer_first_name: "Rina".into(),
            services_text: "Deep Clean + Unyellowing".into(),
            condition_note: Some("Sol lepas — hati²".into()),
            scan_url: format!("http://app.localhost/scan?code=SKL-7Q4M2X-{n}"),
        }
    }

    #[test]
    fn renders_one_thermal_page_per_label_and_a4_sheets_of_24() {
        let labels: Vec<ItemLabel> = (1..=30).map(label).collect();
        let thermal = render_labels_pdf(&labels, "Soklenn", LabelFormat::Thermal58);
        assert!(thermal.starts_with(b"%PDF-"));
        assert!(String::from_utf8_lossy(&thermal).contains("/Count 30"));
        let a4 = render_labels_pdf(&labels, "Soklenn", LabelFormat::A4);
        assert!(String::from_utf8_lossy(&a4).contains("/Count 2"));
    }

    #[test]
    fn non_ascii_is_replaced() {
        assert_eq!(pdf_text("hati²", 20), b"hati?".to_vec());
        assert_eq!(pdf_text("abcdefgh", 5), b"abcd...".to_vec());
    }
}
