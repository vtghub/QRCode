//! PNG/raster rendering via the `image` crate (behind the `image-io`
//! feature). See `binarize.rs`/`finder.rs` etc. under `decode/` for the
//! reverse direction.

use crate::qrcode::QrCode;
use image::{GrayImage, ImageResult, Luma};
use std::path::Path;

/// Render `qr` to a grayscale image. `module_size` and `quiet_zone` are
/// both in output pixels/modules.
pub fn to_image(qr: &QrCode, module_size: u32, quiet_zone: u32) -> GrayImage {
    let size = qr.size() as u32;
    let dim = (size + quiet_zone * 2) * module_size;
    let mut img = GrayImage::from_pixel(dim, dim, Luma([255u8]));

    for r in 0..qr.size() {
        for c in 0..qr.size() {
            if qr.is_dark(r, c) {
                let x0 = (c as u32 + quiet_zone) * module_size;
                let y0 = (r as u32 + quiet_zone) * module_size;
                for dy in 0..module_size {
                    for dx in 0..module_size {
                        img.put_pixel(x0 + dx, y0 + dy, Luma([0u8]));
                    }
                }
            }
        }
    }
    img
}

pub fn save_png(
    qr: &QrCode,
    module_size: u32,
    quiet_zone: u32,
    path: impl AsRef<Path>,
) -> ImageResult<()> {
    to_image(qr, module_size, quiet_zone).save(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::version::EcLevel;

    #[test]
    fn rendered_image_has_expected_dimensions() {
        let qr = QrCode::encode(b"RASTER TEST", EcLevel::Medium).unwrap();
        let img = to_image(&qr, 3, 4);
        let expected = (qr.size() as u32 + 8) * 3;
        assert_eq!(img.width(), expected);
        assert_eq!(img.height(), expected);
    }

    #[test]
    fn quiet_zone_is_entirely_light() {
        let qr = QrCode::encode(b"QUIET ZONE", EcLevel::Low).unwrap();
        let img = to_image(&qr, 2, 4);
        for x in 0..img.width() {
            assert_eq!(img.get_pixel(x, 0).0, [255]);
        }
    }
}
