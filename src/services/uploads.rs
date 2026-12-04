use std::io::Cursor;

use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, ImageReader};
use laravel::http::UploadedFile;
use laravel::storage;
use laravel::str;

pub const UPLOADS_DISK: &str = "uploads";
pub const MAX_UPLOAD_BYTES: usize = 5 * 1024 * 1024;
pub const MAX_WEBP_BYTES: usize = 300 * 1024;
const MAX_PIXELS: u64 = 50_000_000;

const STEPS: &[(u32, f32)] = &[
    (1600, 80.0),
    (1600, 70.0),
    (1280, 65.0),
    (1024, 60.0),
    (800, 55.0),
    (640, 50.0),
    (480, 40.0),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UploadKind {
    Service,
    Gallery,
    Logo,
    Banner,
    Order,
    Proof,
    Billing,
}

impl UploadKind {
    pub fn dir_name(self) -> &'static str {
        match self {
            Self::Service => "service",
            Self::Gallery => "gallery",
            Self::Logo => "logo",
            Self::Banner => "banner",
            Self::Order => "order",
            Self::Proof => "proof",
            Self::Billing => "billing",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "service" => Some(Self::Service),
            "gallery" => Some(Self::Gallery),
            "logo" => Some(Self::Logo),
            "banner" => Some(Self::Banner),
            "order" => Some(Self::Order),
            "proof" => Some(Self::Proof),
            "billing" => Some(Self::Billing),
            _ => None,
        }
    }

    pub fn is_public(self) -> bool {
        matches!(self, Self::Service | Self::Gallery | Self::Logo | Self::Banner)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum UploadError {
    #[error("Ukuran gambar maksimal 5 MB.")]
    TooLarge,
    #[error("File harus berupa gambar (JPG, PNG, GIF, atau WebP).")]
    InvalidImage,
    #[error("Gambar ini tidak bisa diperkecil di bawah 300 KB. Coba foto lain.")]
    TooComplex,
}

pub fn to_webp(input: &[u8]) -> Result<Vec<u8>, UploadError> {
    if input.is_empty() {
        return Err(UploadError::InvalidImage);
    }
    if input.len() > MAX_UPLOAD_BYTES {
        return Err(UploadError::TooLarge);
    }

    let format = image::guess_format(input).map_err(|_| UploadError::InvalidImage)?;
    if !matches!(
        format,
        ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP | ImageFormat::Gif
    ) {
        return Err(UploadError::InvalidImage);
    }

    let (width, height) = ImageReader::with_format(Cursor::new(input), format)
        .into_dimensions()
        .map_err(|_| UploadError::InvalidImage)?;

    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(UploadError::InvalidImage);
    }

    let decoded = ImageReader::with_format(Cursor::new(input), format)
        .decode()
        .map_err(|_| UploadError::InvalidImage)?;

    for &(max_dim, quality) in STEPS {
        let resized = resize_inside(&decoded, max_dim);
        let encoded = encode_webp(&resized, quality);
        if encoded.len() <= MAX_WEBP_BYTES {
            return Ok(encoded);
        }
    }

    Err(UploadError::TooComplex)
}

fn resize_inside(img: &DynamicImage, max_dim: u32) -> DynamicImage {
    if img.width() <= max_dim && img.height() <= max_dim {
        return img.clone();
    }
    img.resize(max_dim, max_dim, FilterType::Triangle)
}

fn encode_webp(img: &DynamicImage, quality: f32) -> Vec<u8> {
    if img.color().has_alpha() {
        let rgba = img.to_rgba8();
        webp::Encoder::from_rgba(rgba.as_raw(), rgba.width(), rgba.height())
            .encode(quality)
            .to_vec()
    } else {
        let rgb = img.to_rgb8();
        webp::Encoder::from_rgb(rgb.as_raw(), rgb.width(), rgb.height())
            .encode(quality)
            .to_vec()
    }
}

pub async fn save_image(kind: UploadKind, input: Vec<u8>) -> laravel::Result<Result<String, UploadError>> {
    let webp_result = tokio::task::spawn_blocking(move || to_webp(&input))
        .await
        .map_err(|err| laravel::Error::msg(format!("Image processing failed: {err}")))?;

    let webp_bytes = match webp_result {
        Ok(bytes) => bytes,
        Err(err) => return Ok(Err(err)),
    };

    let key = format!("{}/{}.webp", kind.dir_name(), str::random(24));
    storage::disk(UPLOADS_DISK)?.put(&key, webp_bytes).await?;

    Ok(Ok(key))
}

pub async fn save_uploaded_file(kind: UploadKind, file: &UploadedFile) -> laravel::Result<Result<String, UploadError>> {
    if file.size() == 0 {
        return Ok(Err(UploadError::InvalidImage));
    }
    if file.size() > MAX_UPLOAD_BYTES as u64 {
        return Ok(Err(UploadError::TooLarge));
    }
    let bytes = file.bytes().await?;
    save_image(kind, bytes).await
}

pub fn is_upload_key(key: &str) -> bool {
    let Some((kind, filename)) = key.split_once('/') else {
        return false;
    };
    if UploadKind::parse(kind).is_none() || filename.contains('/') || filename.contains("..") {
        return false;
    }
    let Some(stem) = filename.strip_suffix(".webp") else {
        return false;
    };
    (22..=32).contains(&stem.len())
        && stem
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub async fn read_image(key: &str) -> laravel::Result<Option<Vec<u8>>> {
    if !is_upload_key(key) {
        return Ok(None);
    }

    match storage::disk(UPLOADS_DISK)?.get(key).await {
        Ok(bytes) => Ok(Some(bytes.into())),
        Err(err) if err.is::<storage::NotFound>() => Ok(None),
        Err(err) => Err(err),
    }
}

pub async fn delete_image(key: Option<&str>) -> laravel::Result<()> {
    let Some(key) = key.filter(|k| is_upload_key(k)) else {
        return Ok(());
    };
    storage::disk(UPLOADS_DISK)?.delete(key).await
}

pub fn image_url(key: &str) -> String {
    format!("/files/{key}")
}
