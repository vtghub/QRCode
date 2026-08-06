//! A spec-complete QR Code (ISO/IEC 18004) encoder and decoder.
//!
//! See `README.md` for the pitch and `CLAUDE.md` for the module map and
//! implementation conventions.
//!
//! Phase 3 of 8: adds `encoder.rs`, tying segmentation + bitstream +
//! Reed-Solomon + tables together into the interleaved data-bit sequence a
//! QR matrix is built from. Still no public encode API — that's Phase 4's
//! `QrCode`.

mod bitstream;
mod encoder;
pub mod error;
mod gf256;
mod reed_solomon;
mod segment;
mod tables;
pub mod version;

pub use error::QrError;
pub use version::{EcLevel, Version};
