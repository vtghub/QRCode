//! A spec-complete QR Code (ISO/IEC 18004) encoder and decoder.
//!
//! See `README.md` for the pitch and `CLAUDE.md` for the module map and
//! implementation conventions.
//!
//! Phase 4 of 8: adds `matrix.rs` (function-pattern placement + the shared
//! zigzag data traversal), `mask.rs` (best-of-8 mask selection), and
//! `qrcode.rs`'s public `QrCode` — the first phase with a complete,
//! callable encode API (`QrCode::encode`).

mod bitstream;
mod encoder;
pub mod error;
mod gf256;
mod mask;
mod matrix;
mod qrcode;
mod reed_solomon;
mod segment;
mod tables;
pub mod version;

pub use error::QrError;
pub use qrcode::QrCode;
pub use version::{EcLevel, Version};
