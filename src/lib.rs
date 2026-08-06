//! A spec-complete QR Code (ISO/IEC 18004) encoder and decoder.
//!
//! See `README.md` for the pitch and `CLAUDE.md` for the module map and
//! implementation conventions.
//!
//! Phase 6 of 8: adds `decode::decode_matrix` — the decode fast path for an
//! already-sampled grid (e.g. `QrCode::to_matrix()`'s own output). Image
//! decoding (`decode_image`/`decode_file`/`decode_bytes`) lands in Phase 7.

mod bitstream;
pub mod decode;
mod encoder;
pub mod error;
mod gf256;
mod mask;
mod matrix;
mod qrcode;
mod reed_solomon;
pub mod render;
mod segment;
mod tables;
pub mod version;

pub use decode::{DecodedQr, decode_matrix};
pub use error::QrError;
pub use qrcode::QrCode;
pub use version::{EcLevel, Version};
