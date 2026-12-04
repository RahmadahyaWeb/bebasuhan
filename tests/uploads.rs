use std::io::Cursor;

use app::services::uploads::{self, MAX_UPLOAD_BYTES, MAX_WEBP_BYTES, UPLOADS_DISK, UploadError, UploadKind};
use image::{ImageFormat, RgbImage};
use laravel::storage;
use laravel::testing::prelude::*;

fn make_test_png(width: u32, height: u32) -> Vec<u8> {
    let mut img = RgbImage::new(width, height);
    for (x, y, pixel) in img.enumerate_pixels_mut() {
        let r = ((x * 255) / width.max(1)) as u8;
        let g = ((y * 255) / height.max(1)) as u8;
        let b = 180u8;
        *pixel = image::Rgb([r, g, b]);
    }
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, ImageFormat::Png).expect("encode png");
    out.into_inner()
}

fn make_test_jpeg(width: u32, height: u32) -> Vec<u8> {
    let mut img = RgbImage::new(width, height);
    for (x, y, pixel) in img.enumerate_pixels_mut() {
        let r = ((x * 200) / width.max(1)) as u8;
        let g = ((y * 200) / height.max(1)) as u8;
        let b = if (x / 64 + y / 64) % 2 == 0 { 210 } else { 90 };
        *pixel = image::Rgb([r, g, b]);
    }
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, ImageFormat::Jpeg).expect("encode jpeg");
    out.into_inner()
}

#[laravel::test]
fn non_images_and_oversized_files_are_rejected() {
    let text = b"not an image at all";
    assert!(matches!(uploads::to_webp(text), Err(UploadError::InvalidImage)));

    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script></svg>"#;
    assert!(matches!(uploads::to_webp(svg), Err(UploadError::InvalidImage)));

    let too_big = vec![0xFFu8; MAX_UPLOAD_BYTES + 1];
    assert!(matches!(uploads::to_webp(&too_big), Err(UploadError::TooLarge)));
}

#[laravel::test]
fn valid_images_are_resized_and_compressed_under_300kb() {
    let png = make_test_png(2400, 1800);
    let webp = uploads::to_webp(&png).expect("should compress valid png");
    assert!(webp.len() <= MAX_WEBP_BYTES);
    assert_eq!(image::guess_format(&webp).ok(), Some(ImageFormat::WebP));

    let jpeg = make_test_jpeg(2200, 2200);
    assert!(jpeg.len() <= MAX_UPLOAD_BYTES);
    let webp_from_jpg = uploads::to_webp(&jpeg).expect("should compress valid jpeg");
    assert!(webp_from_jpg.len() <= MAX_WEBP_BYTES);
    assert_eq!(image::guess_format(&webp_from_jpg).ok(), Some(ImageFormat::WebP));
}

#[laravel::test]
async fn private_upload_disk_stores_webp_and_authorizes_serving_routes(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(UPLOADS_DISK)?;
    let png = make_test_png(640, 480);

    let key = uploads::save_image(UploadKind::Service, png.clone())
        .await?
        .expect("image saved");
    assert!(uploads::is_upload_key(&key));
    assert!(key.starts_with("service/"));
    assert!(key.ends_with(".webp"));

    disk.assert_exists(&key).await;

    let saved = uploads::read_image(&key).await?.expect("bytes exist");
    assert!(saved.len() <= MAX_WEBP_BYTES);
    assert_eq!(image::guess_format(&saved).ok(), Some(ImageFormat::WebP));

    app.get(uploads::image_url(&key))
        .await
        .assert_ok()
        .assert_header("content-type", "image/webp")
        .assert_header("x-content-type-options", "nosniff");

    // Private order/proof/billing files must not be served without authorization.
    let order_key = uploads::save_image(UploadKind::Order, png.clone())
        .await?
        .expect("order photo saved");
    app.get(uploads::image_url(&order_key)).await.assert_not_found();

    let proof_key = uploads::save_image(UploadKind::Proof, png).await?.expect("proof saved");
    app.get(uploads::image_url(&proof_key)).await.assert_not_found();

    // Path traversal or unknown kinds must 404.
    app.get("/files/unknown/AbCdEfGhIjKlMnOpQrStUvWx.webp")
        .await
        .assert_not_found();
    app.get("/files/service/../../etc/passwd").await.assert_not_found();

    Ok(())
}
