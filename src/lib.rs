//! A spec-complete QR Code (ISO/IEC 18004) encoder and decoder.
//!
//! See `README.md` for the pitch and `CLAUDE.md` for the module map and
//! implementation conventions.
//!
//! Phase 1 of 8: core GF(256)/Reed-Solomon math and spec constant tables.
//! `tables.rs` references `segment::Mode`, added in Phase 2 — this crate
//! does not build standalone until then (see `docs/plans/phase-1-*.md`).

pub mod error;
mod gf256;
mod reed_solomon;
mod tables;
pub mod version;

pub use error::QrError;
pub use version::{EcLevel, Version};
