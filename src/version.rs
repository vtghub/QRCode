//! QR version (symbol size, 1-40) and error-correction level.

use crate::error::QrError;

/// A validated QR version number, 1 through 40.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version(u8);

impl Version {
    pub const MIN: u8 = 1;
    pub const MAX: u8 = 40;

    pub fn new(v: u8) -> Result<Self, QrError> {
        if (Self::MIN..=Self::MAX).contains(&v) {
            Ok(Version(v))
        } else {
            Err(QrError::InvalidVersion(v))
        }
    }

    pub fn value(self) -> u8 {
        self.0
    }

    /// Side length of the symbol in modules: `17 + 4*version`.
    pub fn size(self) -> usize {
        17 + 4 * self.0 as usize
    }

    /// The version-number bit-width range this version falls in, which
    /// determines character-count-indicator widths (spec Table 3).
    pub fn range(self) -> VersionRange {
        match self.0 {
            1..=9 => VersionRange::R1_9,
            10..=26 => VersionRange::R10_26,
            _ => VersionRange::R27_40,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionRange {
    R1_9,
    R10_26,
    R27_40,
}

impl VersionRange {
    /// A representative version in this range, for table lookups that only
    /// depend on the range (not the exact version).
    pub fn representative(self) -> Version {
        match self {
            VersionRange::R1_9 => Version(1),
            VersionRange::R10_26 => Version(10),
            VersionRange::R27_40 => Version(27),
        }
    }
}

/// QR error-correction level. Higher levels tolerate more damage/errors but
/// leave less room for data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EcLevel {
    Low,
    Medium,
    Quartile,
    High,
}

impl EcLevel {
    pub const ALL: [EcLevel; 4] = [
        EcLevel::Low,
        EcLevel::Medium,
        EcLevel::Quartile,
        EcLevel::High,
    ];

    /// Index into the spec's per-level tables (`ECC_CODEWORDS_PER_BLOCK` /
    /// `NUM_ERROR_CORRECTION_BLOCKS` in `tables.rs`), *not* the same as the
    /// 2-bit format-info code (`format_bits`) — the spec orders the block
    /// tables L/M/Q/H but assigns format-info codes non-sequentially.
    pub(crate) fn table_index(self) -> usize {
        match self {
            EcLevel::Low => 0,
            EcLevel::Medium => 1,
            EcLevel::Quartile => 2,
            EcLevel::High => 3,
        }
    }

    /// The 2-bit code used in format info (spec Table 25): a deliberately
    /// non-sequential mapping (`L=01, M=00, Q=11, H=10`), not `table_index`.
    pub fn format_bits(self) -> u8 {
        match self {
            EcLevel::Low => 1,
            EcLevel::Medium => 0,
            EcLevel::Quartile => 3,
            EcLevel::High => 2,
        }
    }

    pub fn from_format_bits(bits: u8) -> Option<Self> {
        match bits {
            1 => Some(EcLevel::Low),
            0 => Some(EcLevel::Medium),
            3 => Some(EcLevel::Quartile),
            2 => Some(EcLevel::High),
            _ => None,
        }
    }
}
