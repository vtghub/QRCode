//! A spec-complete QR Code (ISO/IEC 18004) encoder and decoder.
//!
//! See `README.md` for the pitch and `CLAUDE.md` for the module map and
//! implementation conventions.
//!
//! Phase 2 of 8: adds the bit-level writer/reader and the optimal
//! segmentation DP. As of this phase the crate builds standalone (no
//! public encode/decode API yet — that lands in Phase 3+).

mod bitstream;
pub mod error;
mod gf256;
mod reed_solomon;
mod segment;
mod tables;
pub mod version;

pub use error::QrError;
pub use version::{EcLevel, Version};
