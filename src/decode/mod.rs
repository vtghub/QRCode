//! Decoding: turn a module grid (or, once `binarize`/`finder`/`perspective`
//! land, a real image) back into the original bytes.
//!
//! `decode_matrix` is the fast path — a clean, already-sampled grid, no
//! image geometry involved — and deliberately isolates the
//! bitstream/Reed-Solomon/segment-parsing pipeline from the harder
//! image-decoding problem, so bugs in one don't get confused with the other.

#[cfg(feature = "image-io")]
mod alignment;
#[cfg(feature = "image-io")]
mod binarize;
#[cfg(feature = "image-io")]
mod finder;
mod format_version;
#[cfg(feature = "image-io")]
mod perspective;
mod segments;

use crate::encoder;
use crate::error::QrError;
use crate::mask;
use crate::matrix::Matrix;
use crate::reed_solomon;
use crate::segment::SegmentInfo;
use crate::tables;
use crate::version::{EcLevel, Version};

#[cfg(feature = "image-io")]
use perspective::PerspectiveTransform;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedQr {
    pub version: Version,
    pub level: EcLevel,
    pub mask: u8,
    pub data: Vec<u8>,
}

/// One Reed-Solomon block's error-correction outcome — how much data/EC it
/// carried and how many byte errors correction actually had to fix (`0` for
/// a clean block).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EcBlockReport {
    pub data_len: usize,
    pub ec_len: usize,
    pub errors_corrected: usize,
}

/// Intermediate values a `decode_matrix`/`decode_image` call computed along
/// the way — not needed to just get the decoded bytes, but useful for
/// callers that want to explain the decode (e.g. the web UI's step-by-step
/// trace). Returned alongside the plain `DecodedQr` by the `_verbose`
/// variant of each decode function. Only `PartialEq` (not `Eq`) since the
/// image trace's finder-pattern coordinates are `f64`.
#[derive(Debug, Clone, PartialEq)]
pub struct DecodeTrace {
    /// Which of the two redundant format-info copies was used (1 or 2).
    pub format_info_copy: u8,
    /// The parsed segments (mode + output byte range + bit cost), in order.
    pub segments: Vec<SegmentInfo>,
    /// Per-block error-correction outcome, in block order.
    pub ec_blocks: Vec<EcBlockReport>,
    /// Only set by `decode_image`/`decode_image_verbose` (an image, not an
    /// already-known-good grid, was involved).
    pub image: Option<ImageDecodeTrace>,
}

/// Image-pipeline-specific trace data: the binarized image `decode_image`
/// searched, the 3 finder patterns it found (`(x, y, module_size)` in image
/// pixel coordinates), and the version it estimated from their spacing.
/// Plain data (no `image`-crate types), so this type itself doesn't need to
/// be feature-gated — only the `decode_image`/`decode_image_verbose`
/// functions that populate it are.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageDecodeTrace {
    pub binary_width: usize,
    pub binary_height: usize,
    /// `true` = dark, row-major, `binary_width * binary_height` entries.
    pub binary_dark: Vec<bool>,
    pub finder_top_left: (f64, f64, f64),
    pub finder_top_right: (f64, f64, f64),
    pub finder_bottom_left: (f64, f64, f64),
    pub estimated_version: u8,
}

fn version_from_grid_size(size: usize) -> Result<Version, QrError> {
    if size < 21 || !(size - 17).is_multiple_of(4) {
        return Err(QrError::InvalidImage);
    }
    let v = (size - 17) / 4;
    if !(1..=40).contains(&v) {
        return Err(QrError::InvalidImage);
    }
    Version::new(v as u8)
}

/// Split `bytes` (as produced by `encoder::interleave`) back into per-block
/// byte sequences, given each block's expected length.
fn deinterleave(bytes: &[u8], block_lens: &[usize]) -> Vec<Vec<u8>> {
    let mut blocks: Vec<Vec<u8>> = block_lens
        .iter()
        .map(|&len| Vec::with_capacity(len))
        .collect();
    let max_len = block_lens.iter().copied().max().unwrap_or(0);
    let mut iter = bytes.iter();
    for j in 0..max_len {
        for (b, &len) in block_lens.iter().enumerate() {
            if j < len {
                blocks[b].push(*iter.next().expect("byte count matches block_lens sum"));
            }
        }
    }
    blocks
}

/// Error-correct the interleaved codeword stream: de-interleave into RS
/// blocks (data half using the version/level's actual block-length split,
/// EC half uniform), correct each block, and concatenate the corrected data
/// portions back into one codeword sequence. Also reports each block's
/// data/EC lengths and how many byte errors it actually took to fix.
fn error_correct_codewords(
    version: Version,
    level: EcLevel,
    all_bytes: &[u8],
) -> Result<(Vec<u8>, Vec<EcBlockReport>), QrError> {
    let data_lens = encoder::block_data_lengths(version, level);
    let num_blocks = data_lens.len();
    let ec_len = tables::ec_codewords_per_block(version, level);
    let total_data: usize = data_lens.iter().sum();

    let (data_part, ec_part) = all_bytes.split_at(total_data);
    let data_blocks = deinterleave(data_part, &data_lens);
    let ec_blocks = deinterleave(ec_part, &vec![ec_len; num_blocks]);

    let mut corrected = Vec::with_capacity(total_data);
    let mut reports = Vec::with_capacity(num_blocks);
    for (data_block, ec_block) in data_blocks.into_iter().zip(ec_blocks) {
        let data_len = data_block.len();
        let mut codeword: Vec<u8> = data_block;
        codeword.extend(ec_block);
        let errors_corrected = reed_solomon::correct(&mut codeword, ec_len)?;
        codeword.truncate(codeword.len() - ec_len);
        corrected.extend(codeword);
        reports.push(EcBlockReport {
            data_len,
            ec_len,
            errors_corrected,
        });
    }
    Ok((corrected, reports))
}

/// Shared body of `decode_matrix`/`decode_matrix_verbose`: decode an
/// already-sampled boolean module grid (`true` = dark), e.g. one produced by
/// `QrCode::to_matrix()`. This is the fast path used for round-trip testing
/// and for callers that already have a clean bitmap; see
/// `decode_image`/`decode_file`/`decode_bytes` (behind the `image-io`
/// feature) for decoding real photos.
fn decode_matrix_internal(grid: &[Vec<bool>]) -> Result<(DecodedQr, DecodeTrace), QrError> {
    let size = grid.len();
    if size == 0 || grid.iter().any(|row| row.len() != size) {
        return Err(QrError::InvalidImage);
    }
    let version = version_from_grid_size(size)?;
    let (level, mask_id, format_info_copy) = format_version::read_format_info(grid, size)?;

    let mut m = Matrix::new(version);
    m.draw_function_patterns();
    m.reserve_format_and_version_areas();
    for (r, row) in grid.iter().enumerate() {
        for (c, &dark) in row.iter().enumerate() {
            if !m.is_function(r, c) {
                m.set(r, c, dark);
            }
        }
    }

    mask::apply_mask(&mut m, mask_id); // XOR is its own inverse: this unmasks.
    let all_bits = m.read_data_bits();

    let total_codewords = tables::total_codewords(version);
    let codeword_bits = &all_bits[..total_codewords * 8];
    let all_bytes: Vec<u8> = codeword_bits
        .chunks(8)
        .map(|c| c.iter().fold(0u8, |acc, &b| (acc << 1) | b as u8))
        .collect();

    let (corrected, ec_blocks) = error_correct_codewords(version, level, &all_bytes)?;
    let (data, segments) = segments::parse_segments_verbose(&corrected, version.range())?;

    Ok((
        DecodedQr {
            version,
            level,
            mask: mask_id,
            data,
        },
        DecodeTrace {
            format_info_copy,
            segments,
            ec_blocks,
            image: None,
        },
    ))
}

/// Decode an already-sampled boolean module grid (`true` = dark). See
/// `decode_matrix_internal`'s doc comment for the fast-path rationale;
/// `decode_matrix_verbose` returns the same result plus a `DecodeTrace`.
pub fn decode_matrix(grid: &[Vec<bool>]) -> Result<DecodedQr, QrError> {
    decode_matrix_internal(grid).map(|(decoded, _)| decoded)
}

/// Like [`decode_matrix`], but also returns the intermediate values computed
/// along the way (format-info copy used, parsed segments, per-block
/// error-correction outcome) for callers that want to explain the decode.
pub fn decode_matrix_verbose(grid: &[Vec<bool>]) -> Result<(DecodedQr, DecodeTrace), QrError> {
    decode_matrix_internal(grid)
}

#[cfg(feature = "image-io")]
fn map_grid_to_image(
    grid_x: f64,
    grid_y: f64,
    grid_to_unit: &PerspectiveTransform,
    unit_to_image: &PerspectiveTransform,
) -> (f64, f64) {
    let (u, v) = grid_to_unit.apply(grid_x, grid_y);
    unit_to_image.apply(u, v)
}

#[cfg(feature = "image-io")]
fn estimate_version(triple: &finder::FinderTriple) -> Result<Version, QrError> {
    let module_size = (triple.top_left.module_size
        + triple.top_right.module_size
        + triple.bottom_left.module_size)
        / 3.0;
    if module_size < 0.5 {
        return Err(QrError::HomographyFailed);
    }
    let dist_tl_tr = ((triple.top_right.x - triple.top_left.x).powi(2)
        + (triple.top_right.y - triple.top_left.y).powi(2))
    .sqrt();
    let dist_tl_bl = ((triple.bottom_left.x - triple.top_left.x).powi(2)
        + (triple.bottom_left.y - triple.top_left.y).powi(2))
    .sqrt();
    let modules_between = ((dist_tl_tr + dist_tl_bl) / 2.0) / module_size;
    let raw_size = modules_between.round() + 7.0;
    let v = ((raw_size - 17.0) / 4.0).round().clamp(1.0, 40.0) as u8;
    Version::new(v).map_err(|_| QrError::HomographyFailed)
}

/// Build the grid-space<->image-space correspondence and the resulting
/// perspective transform. The 4th point (beyond the 3 finder centers) is
/// the refined alignment-pattern center for versions >= 2, or the
/// parallelogram-law estimate for version 1 (which has no alignment
/// pattern) — see this module's doc comment for the accuracy tradeoff that
/// implies for version 1 under strong perspective skew.
#[cfg(feature = "image-io")]
fn build_transform(
    img: &binarize::BinaryImage,
    triple: &finder::FinderTriple,
    version: Version,
) -> PerspectiveTransform {
    let size = version.size() as f64;
    let tl_grid = (3.5, 3.5);
    let tr_grid = (size - 3.5, 3.5);
    let bl_grid = (3.5, size - 3.5);
    let br_grid_estimate = (size - 3.5, size - 3.5);

    let tl_img = (triple.top_left.x, triple.top_left.y);
    let tr_img = (triple.top_right.x, triple.top_right.y);
    let bl_img = (triple.bottom_left.x, triple.bottom_left.y);
    let br_img_estimate = (
        tr_img.0 + bl_img.0 - tl_img.0,
        tr_img.1 + bl_img.1 - tl_img.1,
    );

    let (br_grid, br_img) = if version.value() >= 2 {
        let provisional_grid_to_unit = PerspectiveTransform::from_unit_square_to_quad(
            tl_grid,
            tr_grid,
            br_grid_estimate,
            bl_grid,
        )
        .inverse();
        let provisional_unit_to_img =
            PerspectiveTransform::from_unit_square_to_quad(tl_img, tr_img, br_img_estimate, bl_img);

        let positions = tables::alignment_pattern_positions(version);
        let last = *positions
            .last()
            .expect("version >= 2 always has alignment patterns") as f64;
        let align_grid = (last + 0.5, last + 0.5);
        let (expected_x, expected_y) = map_grid_to_image(
            align_grid.0,
            align_grid.1,
            &provisional_grid_to_unit,
            &provisional_unit_to_img,
        );

        let module_size = (triple.top_left.module_size + triple.top_right.module_size) / 2.0;
        match alignment::locate_alignment_pattern(img, expected_x, expected_y, module_size) {
            Some(refined) => (align_grid, refined),
            None => (br_grid_estimate, br_img_estimate),
        }
    } else {
        (br_grid_estimate, br_img_estimate)
    };

    let grid_to_unit =
        PerspectiveTransform::from_unit_square_to_quad(tl_grid, tr_grid, br_grid, bl_grid)
            .inverse();
    let unit_to_img =
        PerspectiveTransform::from_unit_square_to_quad(tl_img, tr_img, br_img, bl_img);

    // Compose into a single transform accepting *normalized* [0,1] grid
    // coordinates (what `sample_grid` feeds in): map the whole symbol's
    // outer corners (0,0)-(size,size) through the grid->unit->image
    // composition above to find their image-space positions, then those
    // positions themselves are exactly the quad that normalized (0,0)-(1,1)
    // should map to.
    let corners_grid = [(0.0, 0.0), (size, 0.0), (size, size), (0.0, size)];
    let corners_img: Vec<(f64, f64)> = corners_grid
        .iter()
        .map(|&(gx, gy)| map_grid_to_image(gx, gy, &grid_to_unit, &unit_to_img))
        .collect();
    PerspectiveTransform::from_unit_square_to_quad(
        corners_img[0],
        corners_img[1],
        corners_img[2],
        corners_img[3],
    )
}

#[cfg(feature = "image-io")]
fn sample_grid(
    img: &binarize::BinaryImage,
    transform: &PerspectiveTransform,
    version: Version,
) -> Result<Vec<Vec<bool>>, QrError> {
    let size = version.size();
    let mut grid = vec![vec![false; size]; size];
    for (r, row) in grid.iter_mut().enumerate() {
        for (c, cell) in row.iter_mut().enumerate() {
            let (gx, gy) = (
                (c as f64 + 0.5) / size as f64,
                (r as f64 + 0.5) / size as f64,
            );
            let (px, py) = transform.apply(gx, gy);
            if px < 0.0 || py < 0.0 {
                return Err(QrError::HomographyFailed);
            }
            let (px, py) = (px.round() as usize, py.round() as usize);
            if px >= img.width || py >= img.height {
                return Err(QrError::HomographyFailed);
            }
            *cell = img.get(px, py);
        }
    }
    Ok(grid)
}

/// Shared body of `decode_image`/`decode_image_verbose`: locate finder
/// patterns, correct for rotation/perspective skew, sample the module grid,
/// then defer to `decode_matrix_internal` for the rest of the pipeline.
#[cfg(feature = "image-io")]
fn decode_image_internal(image: &image::DynamicImage) -> Result<(DecodedQr, DecodeTrace), QrError> {
    let bin = binarize::binarize(image);
    let triple = finder::locate_finder_patterns(&bin)?;
    let version = estimate_version(&triple)?;
    let transform = build_transform(&bin, &triple, version);
    let grid = sample_grid(&bin, &transform, version)?;

    // Versions >= 7 carry their own version number in two redundant,
    // BCH-protected places in the symbol. Unlike `decode_matrix` (given an
    // already-known-good grid, so it trusts size alone), a size estimated
    // from noisy photo geometry can plausibly be off by one version step —
    // cross-check against the symbol's own claim rather than silently
    // decoding against a mis-estimated version.
    if version.value() >= 7
        && let Ok(encoded_version) = format_version::read_version_info(&grid, version.size())
        && encoded_version != version.value()
    {
        return Err(QrError::VersionInfoUnrecoverable);
    }

    let (decoded, mut trace) = decode_matrix_internal(&grid)?;
    trace.image = Some(ImageDecodeTrace {
        binary_width: bin.width,
        binary_height: bin.height,
        binary_dark: bin.dark.clone(),
        finder_top_left: (
            triple.top_left.x,
            triple.top_left.y,
            triple.top_left.module_size,
        ),
        finder_top_right: (
            triple.top_right.x,
            triple.top_right.y,
            triple.top_right.module_size,
        ),
        finder_bottom_left: (
            triple.bottom_left.x,
            triple.bottom_left.y,
            triple.bottom_left.module_size,
        ),
        estimated_version: version.value(),
    });
    Ok((decoded, trace))
}

/// Decode a QR code from an already-loaded image (a real photo, screenshot,
/// or rendered PNG). `decode_image_verbose` returns the same result plus a
/// `DecodeTrace` (with `image: Some(..)`) for callers that want to explain
/// the decode — which finder patterns were found and where, how many byte
/// errors correction had to fix, etc.
#[cfg(feature = "image-io")]
pub fn decode_image(image: &image::DynamicImage) -> Result<DecodedQr, QrError> {
    decode_image_internal(image).map(|(decoded, _)| decoded)
}

/// See [`decode_image`]; also returns the `DecodeTrace` intermediate values.
#[cfg(feature = "image-io")]
pub fn decode_image_verbose(
    image: &image::DynamicImage,
) -> Result<(DecodedQr, DecodeTrace), QrError> {
    decode_image_internal(image)
}

/// Load an image from `path` (via the `image` crate's format auto-detection)
/// and decode it.
#[cfg(feature = "image-io")]
pub fn decode_file(path: impl AsRef<std::path::Path>) -> Result<DecodedQr, QrError> {
    let image = image::open(path).map_err(|_| QrError::InvalidImage)?;
    decode_image(&image)
}

/// Decode an in-memory encoded image (PNG/JPEG/etc. bytes, auto-detected).
#[cfg(feature = "image-io")]
pub fn decode_bytes(bytes: &[u8]) -> Result<DecodedQr, QrError> {
    let image = image::load_from_memory(bytes).map_err(|_| QrError::InvalidImage)?;
    decode_image(&image)
}

#[cfg(all(test, feature = "image-io"))]
mod image_tests {
    use super::*;
    use crate::qrcode::QrCode;
    use crate::render;
    use image::{DynamicImage, GrayImage, Luma};

    /// Warp `src` so its 4 corners land at `quad` (top-left, top-right,
    /// bottom-right, bottom-left, in that order) within a `canvas_w x
    /// canvas_h` white canvas — inverse-sampled (canvas -> source) so the
    /// result has no gaps, unlike a naive forward splat.
    fn warp_image(
        src: &GrayImage,
        quad: [(f64, f64); 4],
        canvas_w: u32,
        canvas_h: u32,
    ) -> GrayImage {
        let (src_w, src_h) = (src.width() as f64, src.height() as f64);
        let unit_to_canvas =
            PerspectiveTransform::from_unit_square_to_quad(quad[0], quad[1], quad[2], quad[3]);
        let canvas_to_unit = unit_to_canvas.inverse();

        let mut canvas = GrayImage::from_pixel(canvas_w, canvas_h, Luma([255]));
        for y in 0..canvas_h {
            for x in 0..canvas_w {
                let (u, v) = canvas_to_unit.apply(x as f64 + 0.5, y as f64 + 0.5);
                if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
                    continue;
                }
                let sx = (u * src_w).clamp(0.0, src_w - 1.0) as u32;
                let sy = (v * src_h).clamp(0.0, src_h - 1.0) as u32;
                canvas.put_pixel(x, y, *src.get_pixel(sx, sy));
            }
        }
        canvas
    }

    fn rotated_quad(w: f64, h: f64, angle_deg: f64, cx: f64, cy: f64) -> [(f64, f64); 4] {
        let angle = angle_deg.to_radians();
        let (cos, sin) = (angle.cos(), angle.sin());
        [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)].map(|(x, y)| {
            let (dx, dy) = (x - w / 2.0, y - h / 2.0);
            (cx + dx * cos - dy * sin, cy + dx * sin + dy * cos)
        })
    }

    #[test]
    fn decodes_an_untransformed_rendered_image() {
        let qr = QrCode::encode(b"IMAGE DECODE HAPPY PATH", EcLevel::Medium).unwrap();
        let img = render::raster::to_image(&qr, 6, 4);
        let decoded = decode_image(&DynamicImage::ImageLuma8(img)).unwrap();
        assert_eq!(decoded.data, b"IMAGE DECODE HAPPY PATH");
    }

    #[test]
    fn image_trace_reports_plausible_finder_patterns_and_version() {
        let qr = QrCode::encode(b"IMAGE TRACE CHECK", EcLevel::Medium).unwrap();
        let img = render::raster::to_image(&qr, 6, 4);
        let (decoded, trace) = decode_image_verbose(&DynamicImage::ImageLuma8(img)).unwrap();
        assert_eq!(decoded.data, b"IMAGE TRACE CHECK");

        let image_trace = trace
            .image
            .expect("decode_image_verbose always populates `image`");
        assert_eq!(image_trace.estimated_version, qr.version().value());
        assert_eq!(
            image_trace.binary_dark.len(),
            image_trace.binary_width * image_trace.binary_height
        );
        for (x, y, module_size) in [
            image_trace.finder_top_left,
            image_trace.finder_top_right,
            image_trace.finder_bottom_left,
        ] {
            assert!(x >= 0.0 && x < image_trace.binary_width as f64);
            assert!(y >= 0.0 && y < image_trace.binary_height as f64);
            assert!(module_size > 0.0);
        }
    }

    #[test]
    fn decodes_a_rotated_image() {
        let qr = QrCode::encode(b"ROTATED 1234567890", EcLevel::High).unwrap();
        let img = render::raster::to_image(&qr, 6, 4);
        let (w, h) = (img.width() as f64, img.height() as f64);
        let canvas_dim = ((w.max(h)) * 1.6) as u32;
        let center = canvas_dim as f64 / 2.0;
        let quad = rotated_quad(w, h, 17.0, center, center);
        let warped = warp_image(&img, quad, canvas_dim, canvas_dim);
        let decoded = decode_image(&DynamicImage::ImageLuma8(warped)).unwrap();
        assert_eq!(decoded.data, b"ROTATED 1234567890");
    }

    #[test]
    fn decodes_an_image_under_mild_perspective_skew() {
        let qr = QrCode::encode(b"SKEWED TEXT", EcLevel::High).unwrap();
        let img = render::raster::to_image(&qr, 8, 4);
        let (w, h) = (img.width() as f64, img.height() as f64);
        let canvas_dim = (w.max(h) * 1.5) as u32;
        let margin = w * 0.15;
        // A trapezoid: top edge narrower than the bottom, simulating a
        // camera looking slightly down at the symbol.
        let quad = [
            (margin + w * 0.08, margin),
            (margin + w * 0.92, margin),
            (margin + w, margin + h),
            (margin, margin + h),
        ];
        let warped = warp_image(&img, quad, canvas_dim, canvas_dim);
        let decoded = decode_image(&DynamicImage::ImageLuma8(warped)).unwrap();
        assert_eq!(decoded.data, b"SKEWED TEXT");
    }

    #[test]
    fn decodes_higher_version_with_alignment_pattern_after_rotation() {
        // Version >= 2 exercises the alignment-pattern search path.
        let data = vec![b'Q'; 60];
        let qr = QrCode::encode_with_min_version(&data, EcLevel::High, Version::new(5).unwrap())
            .unwrap();
        assert!(qr.version().value() >= 5);
        let img = render::raster::to_image(&qr, 4, 4);
        let (w, h) = (img.width() as f64, img.height() as f64);
        let canvas_dim = ((w.max(h)) * 1.6) as u32;
        let center = canvas_dim as f64 / 2.0;
        let quad = rotated_quad(w, h, -11.0, center, center);
        let warped = warp_image(&img, quad, canvas_dim, canvas_dim);
        let decoded = decode_image(&DynamicImage::ImageLuma8(warped)).unwrap();
        assert_eq!(decoded.data, data);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::qrcode::QrCode;

    #[test]
    fn round_trips_through_encode_then_decode_matrix() {
        let inputs: &[&[u8]] = &[
            b"HELLO WORLD",
            b"0123456789",
            b"the quick brown fox jumps over the lazy dog 1234567890 !@#$",
            b"",
            b"A",
        ];
        for &data in inputs {
            for &level in &EcLevel::ALL {
                let qr = QrCode::encode(data, level).unwrap();
                let decoded = decode_matrix(&qr.to_matrix()).unwrap();
                assert_eq!(decoded.data, data, "level={level:?} data={data:?}");
                assert_eq!(decoded.version, qr.version());
                assert_eq!(decoded.level, level);
                assert_eq!(decoded.mask, qr.mask());
            }
        }
    }

    #[test]
    fn round_trips_across_every_version_and_level() {
        // Exercise version-range boundaries (9->10, 26->27) explicitly, plus
        // every version overall, across all 4 EC levels: this is the
        // strongest single correctness signal for the whole pipeline (
        // segmentation, RS block split/interleave, matrix placement, mask
        // selection, and their exact inverses on decode all have to agree).
        for v in 1..=40u8 {
            let version = Version::new(v).unwrap();
            for &level in &EcLevel::ALL {
                let capacity_bytes = tables::total_data_codewords(version, level);
                let overhead_bits =
                    4 + tables::char_count_bits(crate::segment::Mode::Byte, version.range());
                let max_bytes = ((capacity_bytes * 8).saturating_sub(overhead_bits as usize)) / 8;
                if max_bytes == 0 {
                    continue;
                }
                // Varied, not-all-identical payload so byte/numeric/alnum
                // segmentation logic all get exercised somewhere in the run.
                let data: Vec<u8> = (0..max_bytes).map(|i| b"Ab3 "[i % 4]).collect();
                let qr = QrCode::encode_with_min_version(&data, level, Version::new(1).unwrap())
                    .unwrap_or_else(|e| panic!("v{v} {level:?} encode failed: {e}"));
                let decoded = decode_matrix(&qr.to_matrix())
                    .unwrap_or_else(|e| panic!("v{v} {level:?} decode failed: {e}"));
                assert_eq!(decoded.data, data, "v{v} {level:?}");
            }
        }
    }

    #[test]
    fn corrupted_codewords_within_ec_capacity_still_decode_correctly() {
        let qr = QrCode::encode(b"ERROR CORRECTION TEST 1234567890", EcLevel::High).unwrap();
        let mut grid = qr.to_matrix();
        // Flip a data module (not a function pattern module) to simulate
        // real-world damage; High EC level should absorb this.
        let mut flipped = 0;
        'outer: for (r, row) in grid.iter_mut().enumerate().skip(8) {
            for (c, cell) in row.iter_mut().enumerate().skip(8) {
                // Skip the format/version reserved corridors near row/col 8
                // by starting well inside the data area; flip a handful of
                // scattered bits.
                if (r + c) % 17 == 0 {
                    *cell = !*cell;
                    flipped += 1;
                    if flipped >= 4 {
                        break 'outer;
                    }
                }
            }
        }
        let (decoded, trace) = decode_matrix_verbose(&grid).unwrap();
        assert_eq!(decoded.data, b"ERROR CORRECTION TEST 1234567890");
        let total_errors_corrected: usize =
            trace.ec_blocks.iter().map(|b| b.errors_corrected).sum();
        assert!(
            total_errors_corrected > 0,
            "expected the flipped bits to require error correction"
        );
    }

    #[test]
    fn wrong_size_grid_is_rejected() {
        let grid = vec![vec![false; 22]; 22]; // not a valid 17+4v size
        assert_eq!(decode_matrix(&grid), Err(QrError::InvalidImage));
    }

    #[test]
    fn verbose_decode_segments_match_encode_segments() {
        let data = b"SEGMENT TRACE ROUND TRIP 1234567890";
        let qr = QrCode::encode(data, EcLevel::Quartile).unwrap();
        let (decoded, trace) = decode_matrix_verbose(&qr.to_matrix()).unwrap();
        assert_eq!(decoded.data, data);

        assert_eq!(qr.segments().len(), trace.segments.len());
        for (enc, dec) in qr.segments().iter().zip(trace.segments.iter()) {
            assert_eq!(enc.mode, dec.mode);
            assert_eq!(enc.bit_cost, dec.bit_cost);
        }
        let encode_total: u32 = qr.segments().iter().map(|s| s.bit_cost).sum();
        let decode_total: u32 = trace.segments.iter().map(|s| s.bit_cost).sum();
        assert_eq!(encode_total, decode_total);
    }
}
