//! A spec-complete QR Code (ISO/IEC 18004) encoder and decoder.
//!
//! See `README.md` for the pitch and `CLAUDE.md` for the module map and
//! implementation conventions.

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

pub use decode::{DecodeTrace, DecodedQr, EcBlockReport, decode_matrix, decode_matrix_verbose};
pub use error::QrError;
pub use qrcode::QrCode;
pub use segment::{Mode, SegmentInfo};
pub use version::{EcLevel, Version};
