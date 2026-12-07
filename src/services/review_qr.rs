//! Print-ready Google review QR frame (PRD A5/A6 + E7). One layout drawn at 300 dpi, used as the PNG
//! download and placed full-page in the A5/A6 PDFs. Ported from the Next.js `lib/review-qr.ts` layout.

use std::sync::{Arc, OnceLock};

use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref};
use qrcode::{Color, EcLevel, QrCode};
use resvg::{tiny_skia, usvg};

use crate::services::maps::google_review_url;

/// Geist (SIL OFL 1.1), embedded so the frame renders the same on any server, with or without system fonts.
const FONT: &[u8] = include_bytes!("../../resources/fonts/Geist-Regular.ttf");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QrFormat {
    Png,
    PdfA5,
    PdfA6,
}

impl QrFormat {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "png" => Some(Self::Png),
            "pdf-a5" => Some(Self::PdfA5),
            "pdf-a6" => Some(Self::PdfA6),
            _ => None,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::PdfA5 => "pdf-a5",
            Self::PdfA6 => "pdf-a6",
        }
    }
}

pub struct QrShop<'a> {
    pub name: &'a str,
    pub place_id: &'a str,
    pub logo: Option<&'a [u8]>,
}

const RATIO: f32 = 148.0 / 105.0;

fn mm_to_px300(mm: f32) -> u32 {
    (mm / 25.4 * 300.0).round() as u32
}

/// A6 at 300 dpi.
pub fn png_width() -> u32 {
    mm_to_px300(105.0)
}

fn esc(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '&' | '<' | '>' | '"' | '\'' => format!("&#{};", c as u32),
            c => c.to_string(),
        })
        .collect()
}

/// Up to two lines of roughly `max` characters, breaking on spaces.
fn wrap(text: &str, max: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        if !cur.is_empty() && cur.chars().count() + 1 + word.chars().count() > max {
            lines.push(std::mem::take(&mut cur));
            cur = word.to_owned();
        } else if cur.is_empty() {
            cur = word.to_owned();
        } else {
            cur = format!("{cur} {word}");
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    if lines.len() > 2 {
        let rest: String = lines[1..].join(" ").chars().take(max - 1).collect();
        lines = vec![lines[0].clone(), format!("{rest}…")];
    }
    lines
}

/// QR modules as one path, with a 2-module quiet zone inside `size`.
fn qr_path(payload: &str, x: f32, y: f32, size: f32) -> String {
    let Ok(code) = QrCode::with_error_correction_level(payload.as_bytes(), EcLevel::M) else {
        return String::new();
    };
    let n = code.width();
    let m = size / (n + 4) as f32;
    let mut d = String::new();
    for row in 0..n {
        for col in 0..n {
            if code[(col, row)] == Color::Dark {
                let (px, py) = (x + (col + 2) as f32 * m, y + (row + 2) as f32 * m);
                // overlap a hair so anti-aliasing leaves no seams between modules
                d.push_str(&format!(
                    "M{px:.2} {py:.2}h{:.2}v{:.2}h-{:.2}z",
                    m + 0.3,
                    m + 0.3,
                    m + 0.3
                ));
            }
        }
    }
    format!(r##"<path d="{d}" fill="#141414"/>"##)
}

fn options() -> &'static usvg::Options<'static> {
    static OPTIONS: OnceLock<usvg::Options<'static>> = OnceLock::new();
    OPTIONS.get_or_init(|| {
        let mut db = usvg::fontdb::Database::new();
        db.load_font_data(FONT.to_vec());
        usvg::Options {
            font_family: "Geist".into(),
            fontdb: Arc::new(db),
            ..usvg::Options::default()
        }
    })
}

pub fn render_png(shop: &QrShop<'_>, width: u32) -> laravel::Result<Vec<u8>> {
    let w = width as f32;
    let h = (w * RATIO).round();
    let u = w / 1240.0;
    let logo = (170.0 * u).round();
    let qr = (720.0 * u).round();
    let name_lines = wrap(shop.name, 20);
    let name_y = 150.0 * u + logo + 110.0 * u;
    let cta_y = name_y + name_lines.len() as f32 * 92.0 * u + 40.0 * u;
    let qr_top = (cta_y + 150.0 * u).round();
    let initial = esc(&shop
        .name
        .trim()
        .chars()
        .next()
        .map_or("J".into(), |c| c.to_uppercase().collect::<String>()));
    let cx = w / 2.0;

    let logo_placeholder = if shop.logo.is_some() {
        String::new()
    } else {
        format!(
            r##"<circle cx="{cx}" cy="{}" r="{}" fill="#141414"/><text x="{cx}" y="{}" font-size="{}" font-weight="700" fill="#ffffff" text-anchor="middle">{initial}</text>"##,
            150.0 * u + logo / 2.0,
            logo / 2.0,
            150.0 * u + logo / 2.0 + 30.0 * u,
            88.0 * u
        )
    };
    let names: String = name_lines
        .iter()
        .enumerate()
        .map(|(i, l)| {
            format!(
                r##"<text x="{cx}" y="{}" font-size="{}" font-weight="700" fill="#141414" text-anchor="middle">{}</text>"##,
                name_y + i as f32 * 92.0 * u,
                80.0 * u,
                esc(l)
            )
        })
        .collect();
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" font-family="Geist">
<rect width="100%" height="100%" fill="#ffffff"/>
<rect x="{b}" y="{b}" width="{bw}" height="{bh}" rx="{rx}" fill="none" stroke="#141414" stroke-width="{sw}"/>
{logo_placeholder}{names}
<text x="{cx}" y="{cta_y}" font-size="{cta}" fill="#141414" text-anchor="middle">Puas dengan hasilnya?</text>
<text x="{cx}" y="{cta2}" font-size="{cta}" font-weight="700" fill="#141414" text-anchor="middle">Ulas kami di Google Maps</text>
{qr_path}
<text x="{cx}" y="{hint_y}" font-size="{hint}" fill="#636363" text-anchor="middle">Arahkan kamera HP ke kode ini</text>
</svg>"##,
        b = 36.0 * u,
        bw = w - 72.0 * u,
        bh = h - 72.0 * u,
        rx = 48.0 * u,
        sw = 6.0 * u,
        cta = 50.0 * u,
        cta2 = cta_y + 66.0 * u,
        qr_path = qr_path(&google_review_url(shop.place_id), ((w - qr) / 2.0).round(), qr_top, qr),
        hint_y = qr_top + qr + 80.0 * u,
        hint = 40.0 * u,
    );

    let tree = usvg::Tree::from_str(&svg, options()).map_err(|e| laravel::Error::msg(e.to_string()))?;
    let mut pixmap =
        tiny_skia::Pixmap::new(width, h as u32).ok_or_else(|| laravel::Error::msg("ukuran QR tidak valid"))?;
    resvg::render(&tree, tiny_skia::Transform::default(), &mut pixmap.as_mut());
    // The page is fully opaque, so premultiplied RGBA equals straight RGBA here.
    let mut img = image::RgbaImage::from_raw(width, h as u32, pixmap.take())
        .ok_or_else(|| laravel::Error::msg("gagal membuat gambar QR"))?;

    if let Some(bytes) = shop.logo
        && let Ok(decoded) = image::load_from_memory(bytes)
    {
        let size = logo as u32;
        let round = decoded
            .resize_to_fill(size, size, image::imageops::FilterType::Triangle)
            .to_rgba8();
        let (left, top) = (((w - logo) / 2.0).round() as u32, (150.0 * u).round() as u32);
        let r = logo / 2.0;
        for (x, y, px) in round.enumerate_pixels() {
            let (dx, dy) = (x as f32 + 0.5 - r, y as f32 + 0.5 - r);
            let edge = (r - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
            let a = f32::from(px[3]) / 255.0 * edge;
            if a <= 0.0 {
                continue;
            }
            let dst = img.get_pixel_mut(left + x, top + y);
            for c in 0..3 {
                dst[c] = (f32::from(px[c]) * a + f32::from(dst[c]) * (1.0 - a)).round() as u8;
            }
        }
    }

    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png)
        .map_err(|e| laravel::Error::msg(e.to_string()))?;
    Ok(out.into_inner())
}

/// A5 = 148×210 mm, A6 = 105×148 mm (PDF points). The frame image fills the page.
pub fn render_pdf(shop: &QrShop<'_>, format: QrFormat) -> laravel::Result<Vec<u8>> {
    let (pw, ph, px_w) = match format {
        QrFormat::PdfA5 => (419.53, 595.28, mm_to_px300(148.0)),
        _ => (297.64, 419.53, png_width()),
    };
    let png = render_png(shop, px_w)?;
    let rgb = image::load_from_memory(&png)
        .map_err(|e| laravel::Error::msg(e.to_string()))?
        .to_rgb8();
    let (iw, ih) = rgb.dimensions();
    let data = miniz_oxide::deflate::compress_to_vec_zlib(rgb.as_raw(), 6);

    let mut pdf = Pdf::new();
    let (catalog_id, tree_id, page_id, content_id, image_id, info_id) = (
        Ref::new(1),
        Ref::new(2),
        Ref::new(3),
        Ref::new(4),
        Ref::new(5),
        Ref::new(6),
    );
    let title = format!("QR ulasan {}", shop.name);
    let title: String = title.chars().map(|c| if c.is_ascii() { c } else { '?' }).collect();
    pdf.document_info(info_id)
        .title(pdf_writer::TextStr(&title))
        .creator(pdf_writer::TextStr("Bebasuhan"));
    pdf.catalog(catalog_id).pages(tree_id);
    pdf.pages(tree_id).kids([page_id]).count(1);

    let mut image = pdf.image_xobject(image_id, &data);
    image.filter(Filter::FlateDecode);
    image.width(iw as i32);
    image.height(ih as i32);
    image.color_space().device_rgb();
    image.bits_per_component(8);
    image.finish();

    let mut content = Content::new();
    content.save_state();
    content.transform([pw, 0.0, 0.0, ph, 0.0, 0.0]);
    content.x_object(Name(b"Im1"));
    content.restore_state();
    pdf.stream(content_id, &content.finish());

    let mut page = pdf.page(page_id);
    page.media_box(Rect::new(0.0, 0.0, pw, ph));
    page.parent(tree_id);
    page.contents(content_id);
    page.resources().x_objects().pair(Name(b"Im1"), image_id);
    page.finish();

    Ok(pdf.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHOP: QrShop<'static> = QrShop {
        name: "Soklenn Shoe Care & Repaint Jakarta Selatan",
        place_id: "ChIJN1t_tDeuEmsRUsoyG83frY4",
        logo: None,
    };

    #[test]
    fn wrap_caps_at_two_lines() {
        let lines = wrap(SHOP.name, 20);
        assert_eq!(lines.len(), 2);
        assert!(lines[1].ends_with('…'));
        assert_eq!(wrap("Soklenn", 20), vec!["Soklenn"]);
    }

    #[test]
    fn png_is_a6_at_300_dpi() {
        let png = render_png(&SHOP, png_width()).unwrap();
        let img = image::load_from_memory(&png).unwrap();
        assert_eq!((img.width(), img.height()), (1240, 1748));
    }

    #[test]
    fn pdf_has_a_series_media_box() {
        let a5 = render_pdf(&SHOP, QrFormat::PdfA5).unwrap();
        assert!(a5.starts_with(b"%PDF-"));
        assert!(String::from_utf8_lossy(&a5).contains("/MediaBox [0 0 419.53 595.28]"));
        let a6 = render_pdf(&SHOP, QrFormat::PdfA6).unwrap();
        assert!(String::from_utf8_lossy(&a6).contains("/MediaBox [0 0 297.64 419.53]"));
    }
}
