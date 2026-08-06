//! Thin `wasm-bindgen` wrapper around the `qrcode` crate for the browser
//! testing UI in `web/`. No encode/decode logic lives here — every export
//! is a direct call into already-tested crate functions.
//!
//! `decode_rgba` deliberately takes a raw RGBA pixel buffer rather than
//! encoded image bytes: the browser (`<canvas>.getImageData()`) does all
//! file-format decoding (PNG/JPEG/webcam frame/whatever) natively, so this
//! crate never needs to compile `image`'s PNG/JPEG codec *parsing* path to
//! `wasm32-unknown-unknown` — only its in-memory buffer construction
//! (`RgbaImage::from_raw`), which has no such risk.
//!
//! Both `encode`/`decode_rgba` also surface the crate's step-by-step trace
//! data (`QrCode::segments()`/`mask_scores()`, `DecodeTrace`) for the web
//! UI's "how this was encoded/decoded" panels — all of it was already being
//! computed internally, just not previously returned.

use image::{DynamicImage, RgbaImage};
use qrcode::{EcLevel, QrCode, SegmentInfo};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(start)]
fn start() {
    console_error_panic_hook::set_once();
}

fn parse_level(s: &str) -> Result<EcLevel, JsValue> {
    match s {
        "L" => Ok(EcLevel::Low),
        "M" => Ok(EcLevel::Medium),
        "Q" => Ok(EcLevel::Quartile),
        "H" => Ok(EcLevel::High),
        other => Err(JsValue::from_str(&format!(
            "invalid EC level '{other}' (expected L/M/Q/H)"
        ))),
    }
}

fn to_js_err<E: std::fmt::Display>(e: E) -> JsValue {
    JsValue::from_str(&e.to_string())
}

/// One mode-tagged run of text plus its bit cost — the JS-facing shape of
/// `qrcode::SegmentInfo`.
#[wasm_bindgen]
pub struct SegmentInfoJs {
    mode: String,
    start: u32,
    end: u32,
    bit_cost: u32,
}

#[wasm_bindgen]
impl SegmentInfoJs {
    #[wasm_bindgen(getter)]
    pub fn mode(&self) -> String {
        self.mode.clone()
    }
    #[wasm_bindgen(getter)]
    pub fn start(&self) -> u32 {
        self.start
    }
    #[wasm_bindgen(getter)]
    pub fn end(&self) -> u32 {
        self.end
    }
    #[wasm_bindgen(getter, js_name = bitCost)]
    pub fn bit_cost(&self) -> u32 {
        self.bit_cost
    }
}

fn segment_info_to_js(s: &SegmentInfo) -> SegmentInfoJs {
    SegmentInfoJs {
        mode: format!("{:?}", s.mode),
        start: s.start as u32,
        end: s.end as u32,
        bit_cost: s.bit_cost,
    }
}

/// One Reed-Solomon block's error-correction outcome — the JS-facing shape
/// of `qrcode::decode::EcBlockReport`.
#[wasm_bindgen]
pub struct EcBlockInfoJs {
    data_len: u32,
    ec_len: u32,
    errors_corrected: u32,
}

#[wasm_bindgen]
impl EcBlockInfoJs {
    #[wasm_bindgen(getter, js_name = dataLen)]
    pub fn data_len(&self) -> u32 {
        self.data_len
    }
    #[wasm_bindgen(getter, js_name = ecLen)]
    pub fn ec_len(&self) -> u32 {
        self.ec_len
    }
    #[wasm_bindgen(getter, js_name = errorsCorrected)]
    pub fn errors_corrected(&self) -> u32 {
        self.errors_corrected
    }
}

/// A located finder pattern's center and module size, in source-image pixel
/// coordinates — the JS-facing shape of the `(f64, f64, f64)` tuples in
/// `qrcode::decode::ImageDecodeTrace`.
#[wasm_bindgen]
#[derive(Clone, Copy)]
pub struct FinderPatternJs {
    x: f64,
    y: f64,
    module_size: f64,
}

#[wasm_bindgen]
impl FinderPatternJs {
    #[wasm_bindgen(getter)]
    pub fn x(&self) -> f64 {
        self.x
    }
    #[wasm_bindgen(getter)]
    pub fn y(&self) -> f64 {
        self.y
    }
    #[wasm_bindgen(getter, js_name = moduleSize)]
    pub fn module_size(&self) -> f64 {
        self.module_size
    }
}

fn finder_to_js((x, y, module_size): (f64, f64, f64)) -> FinderPatternJs {
    FinderPatternJs { x, y, module_size }
}

#[wasm_bindgen]
pub struct EncodeResult {
    svg: String,
    version: u8,
    size: u32,
    mask: u8,
    segments: Vec<SegmentInfoJs>,
    mask_scores: Vec<u32>,
    capacity_bits: u32,
    used_data_bits: u32,
    num_ec_blocks: u32,
    ec_codewords_per_block: u32,
    data_codewords_per_block: Vec<u32>,
}

#[wasm_bindgen]
impl EncodeResult {
    #[wasm_bindgen(getter)]
    pub fn svg(&self) -> String {
        self.svg.clone()
    }
    #[wasm_bindgen(getter)]
    pub fn version(&self) -> u8 {
        self.version
    }
    #[wasm_bindgen(getter)]
    pub fn size(&self) -> u32 {
        self.size
    }
    #[wasm_bindgen(getter)]
    pub fn mask(&self) -> u8 {
        self.mask
    }
    /// The chosen segmentation, in order.
    #[wasm_bindgen(getter)]
    pub fn segments(&self) -> Vec<SegmentInfoJs> {
        self.segments.iter().map(segment_info_js_clone).collect()
    }
    /// All 8 candidate masks' penalty scores, indexed by mask number;
    /// `mask()` is the index of the minimum.
    #[wasm_bindgen(getter, js_name = maskScores)]
    pub fn mask_scores(&self) -> Vec<u32> {
        self.mask_scores.clone()
    }
    #[wasm_bindgen(getter, js_name = capacityBits)]
    pub fn capacity_bits(&self) -> u32 {
        self.capacity_bits
    }
    #[wasm_bindgen(getter, js_name = usedDataBits)]
    pub fn used_data_bits(&self) -> u32 {
        self.used_data_bits
    }
    #[wasm_bindgen(getter, js_name = numEcBlocks)]
    pub fn num_ec_blocks(&self) -> u32 {
        self.num_ec_blocks
    }
    #[wasm_bindgen(getter, js_name = ecCodewordsPerBlock)]
    pub fn ec_codewords_per_block(&self) -> u32 {
        self.ec_codewords_per_block
    }
    #[wasm_bindgen(getter, js_name = dataCodewordsPerBlock)]
    pub fn data_codewords_per_block(&self) -> Vec<u32> {
        self.data_codewords_per_block.clone()
    }
}

// `SegmentInfoJs` isn't `Clone` (wasm-bindgen structs can't derive it while
// staying exposable to JS), so build a fresh one from a stored copy instead.
fn segment_info_js_clone(s: &SegmentInfoJs) -> SegmentInfoJs {
    SegmentInfoJs {
        mode: s.mode.clone(),
        start: s.start,
        end: s.end,
        bit_cost: s.bit_cost,
    }
}

/// Encode `text` at the given EC level (`"L"`/`"M"`/`"Q"`/`"H"`), returning
/// an SVG rendering plus the symbol's version/size/mask and a step-by-step
/// trace (segmentation, mask scoring, block layout) for the web UI's
/// "how this was encoded" panel.
#[wasm_bindgen]
pub fn encode(text: &str, level: &str) -> Result<EncodeResult, JsValue> {
    let level = parse_level(level)?;
    let qr = QrCode::encode(text.as_bytes(), level).map_err(to_js_err)?;
    let svg = qrcode::render::svg::to_svg(&qr, 8, 4);
    let used_data_bits: u32 = qr.segments().iter().map(|s| s.bit_cost).sum();
    Ok(EncodeResult {
        svg,
        version: qr.version().value(),
        size: qr.size() as u32,
        mask: qr.mask(),
        segments: qr.segments().iter().map(segment_info_to_js).collect(),
        mask_scores: qr.mask_scores().to_vec(),
        capacity_bits: qr.capacity_bits() as u32,
        used_data_bits,
        num_ec_blocks: qr.num_ec_blocks() as u32,
        ec_codewords_per_block: qr.ec_codewords_per_block() as u32,
        data_codewords_per_block: qr
            .data_codewords_per_block()
            .into_iter()
            .map(|n| n as u32)
            .collect(),
    })
}

#[wasm_bindgen]
pub struct DecodeResult {
    version: u8,
    level: String,
    mask: u8,
    text: String,
    segments: Vec<SegmentInfoJs>,
    ec_blocks: Vec<EcBlockInfoJs>,
    format_info_copy: u8,
    binary_width: u32,
    binary_height: u32,
    binary_dark: Vec<u8>,
    finder_top_left: FinderPatternJs,
    finder_top_right: FinderPatternJs,
    finder_bottom_left: FinderPatternJs,
    estimated_version: u8,
}

#[wasm_bindgen]
impl DecodeResult {
    #[wasm_bindgen(getter)]
    pub fn version(&self) -> u8 {
        self.version
    }
    #[wasm_bindgen(getter)]
    pub fn level(&self) -> String {
        self.level.clone()
    }
    #[wasm_bindgen(getter)]
    pub fn mask(&self) -> u8 {
        self.mask
    }
    #[wasm_bindgen(getter)]
    pub fn text(&self) -> String {
        self.text.clone()
    }
    /// The parsed segments, in order.
    #[wasm_bindgen(getter)]
    pub fn segments(&self) -> Vec<SegmentInfoJs> {
        self.segments.iter().map(segment_info_js_clone).collect()
    }
    /// Per-block error-correction outcome, in block order.
    #[wasm_bindgen(getter, js_name = ecBlocks)]
    pub fn ec_blocks(&self) -> Vec<EcBlockInfoJs> {
        self.ec_blocks
            .iter()
            .map(|b| EcBlockInfoJs {
                data_len: b.data_len,
                ec_len: b.ec_len,
                errors_corrected: b.errors_corrected,
            })
            .collect()
    }
    /// Which of the two redundant format-info copies was used (1 or 2).
    #[wasm_bindgen(getter, js_name = formatInfoCopy)]
    pub fn format_info_copy(&self) -> u8 {
        self.format_info_copy
    }
    #[wasm_bindgen(getter, js_name = binaryWidth)]
    pub fn binary_width(&self) -> u32 {
        self.binary_width
    }
    #[wasm_bindgen(getter, js_name = binaryHeight)]
    pub fn binary_height(&self) -> u32 {
        self.binary_height
    }
    /// The binarized image `decode_image` searched for finder patterns: one
    /// byte per pixel, row-major, `0` (light) or `255` (dark) — ready to
    /// expand into an RGBA canvas preview client-side.
    #[wasm_bindgen(getter, js_name = binaryDark)]
    pub fn binary_dark(&self) -> Vec<u8> {
        self.binary_dark.clone()
    }
    #[wasm_bindgen(getter, js_name = finderTopLeft)]
    pub fn finder_top_left(&self) -> FinderPatternJs {
        self.finder_top_left
    }
    #[wasm_bindgen(getter, js_name = finderTopRight)]
    pub fn finder_top_right(&self) -> FinderPatternJs {
        self.finder_top_right
    }
    #[wasm_bindgen(getter, js_name = finderBottomLeft)]
    pub fn finder_bottom_left(&self) -> FinderPatternJs {
        self.finder_bottom_left
    }
    #[wasm_bindgen(getter, js_name = estimatedVersion)]
    pub fn estimated_version(&self) -> u8 {
        self.estimated_version
    }
}

/// Decode a QR code from a raw RGBA8 pixel buffer (as returned by
/// `CanvasRenderingContext2D.getImageData()`), `width * height * 4` bytes.
/// Always goes through the image pipeline (finder-pattern search,
/// perspective correction), so the returned trace's image-specific fields
/// are always populated.
#[wasm_bindgen]
pub fn decode_rgba(width: u32, height: u32, pixels: &[u8]) -> Result<DecodeResult, JsValue> {
    let image = RgbaImage::from_raw(width, height, pixels.to_vec())
        .ok_or_else(|| JsValue::from_str("pixel buffer length doesn't match width*height*4"))?;
    let (decoded, trace) = qrcode::decode::decode_image_verbose(&DynamicImage::ImageRgba8(image))
        .map_err(to_js_err)?;
    let image_trace = trace
        .image
        .expect("decode_image_verbose always populates the image trace");
    let binary_dark: Vec<u8> = image_trace
        .binary_dark
        .iter()
        .map(|&dark| if dark { 255 } else { 0 })
        .collect();
    Ok(DecodeResult {
        version: decoded.version.value(),
        level: format!("{:?}", decoded.level),
        mask: decoded.mask,
        text: String::from_utf8_lossy(&decoded.data).into_owned(),
        segments: trace.segments.iter().map(segment_info_to_js).collect(),
        ec_blocks: trace
            .ec_blocks
            .iter()
            .map(|b| EcBlockInfoJs {
                data_len: b.data_len as u32,
                ec_len: b.ec_len as u32,
                errors_corrected: b.errors_corrected as u32,
            })
            .collect(),
        format_info_copy: trace.format_info_copy,
        binary_width: image_trace.binary_width as u32,
        binary_height: image_trace.binary_height as u32,
        binary_dark,
        finder_top_left: finder_to_js(image_trace.finder_top_left),
        finder_top_right: finder_to_js(image_trace.finder_top_right),
        finder_bottom_left: finder_to_js(image_trace.finder_bottom_left),
        estimated_version: image_trace.estimated_version,
    })
}
