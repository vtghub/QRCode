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

use image::{DynamicImage, RgbaImage};
use qrcode::{EcLevel, QrCode};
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

#[wasm_bindgen]
pub struct EncodeResult {
    svg: String,
    version: u8,
    size: u32,
    mask: u8,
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
}

/// Encode `text` at the given EC level (`"L"`/`"M"`/`"Q"`/`"H"`), returning
/// an SVG rendering plus the symbol's version/size/mask.
#[wasm_bindgen]
pub fn encode(text: &str, level: &str) -> Result<EncodeResult, JsValue> {
    let level = parse_level(level)?;
    let qr = QrCode::encode(text.as_bytes(), level).map_err(to_js_err)?;
    let svg = qrcode::render::svg::to_svg(&qr, 8, 4);
    Ok(EncodeResult {
        svg,
        version: qr.version().value(),
        size: qr.size() as u32,
        mask: qr.mask(),
    })
}

#[wasm_bindgen]
pub struct DecodeResult {
    version: u8,
    level: String,
    mask: u8,
    text: String,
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
}

/// Decode a QR code from a raw RGBA8 pixel buffer (as returned by
/// `CanvasRenderingContext2D.getImageData()`), `width * height * 4` bytes.
#[wasm_bindgen]
pub fn decode_rgba(width: u32, height: u32, pixels: &[u8]) -> Result<DecodeResult, JsValue> {
    let image = RgbaImage::from_raw(width, height, pixels.to_vec())
        .ok_or_else(|| JsValue::from_str("pixel buffer length doesn't match width*height*4"))?;
    let decoded =
        qrcode::decode::decode_image(&DynamicImage::ImageRgba8(image)).map_err(to_js_err)?;
    Ok(DecodeResult {
        version: decoded.version.value(),
        level: format!("{:?}", decoded.level),
        mask: decoded.mask,
        text: String::from_utf8_lossy(&decoded.data).into_owned(),
    })
}
