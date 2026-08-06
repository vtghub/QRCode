//! The crate's single error type, covering both encode- and decode-side
//! failures. Kept as a plain enum (no `thiserror`) — the variant set is
//! small and fixed, and a proc-macro dependency isn't worth it here.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QrError {
    /// The data doesn't fit in any QR version (1-40) at the requested EC level.
    DataTooLong,
    /// An explicitly requested version is too small for the given data/EC level.
    VersionTooSmall { requested: u8, minimum: u8 },
    /// A version number outside 1-40 was requested.
    InvalidVersion(u8),
    /// A byte/character can't be represented in the requested mode (e.g. a
    /// non-Kanji byte passed to `Mode::Kanji`).
    UnsupportedCharacter,
    /// A Reed–Solomon block had more byte errors than its EC codewords can
    /// correct (or an internal consistency check on the correction failed).
    ReedSolomonUncorrectable,
    /// The bitstream being decoded ended before a required field was read.
    UnexpectedEndOfData,
    /// A mode indicator didn't match any known QR mode.
    InvalidModeIndicator(u8),
    /// Both stored copies of the format info failed BCH error correction.
    FormatInfoUnrecoverable,
    /// Both stored copies of the version info failed BCH error correction,
    /// or disagreed with the version inferred from symbol geometry.
    VersionInfoUnrecoverable,
    /// No finder patterns (or fewer than 3) could be located in the image.
    FinderPatternNotFound,
    /// The 3 finder patterns / alignment pattern don't form a plausible
    /// symbol quadrilateral (degenerate geometry, homography singular).
    HomographyFailed,
    /// The image was too small, empty, or otherwise unusable.
    InvalidImage,
    /// Decoding succeeded structurally but the segment data isn't valid
    /// UTF-8 / a valid ECI-designated encoding for text output.
    InvalidTextEncoding,
}

impl fmt::Display for QrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            QrError::DataTooLong => write!(f, "data too long to fit in any QR version"),
            QrError::VersionTooSmall { requested, minimum } => write!(
                f,
                "requested version {requested} is too small; minimum is {minimum}"
            ),
            QrError::InvalidVersion(v) => write!(f, "invalid QR version {v} (must be 1-40)"),
            QrError::UnsupportedCharacter => {
                write!(f, "character not supported by the requested mode")
            }
            QrError::ReedSolomonUncorrectable => {
                write!(f, "Reed-Solomon block has more errors than it can correct")
            }
            QrError::UnexpectedEndOfData => write!(f, "unexpected end of bitstream"),
            QrError::InvalidModeIndicator(m) => write!(f, "invalid mode indicator {m:#06b}"),
            QrError::FormatInfoUnrecoverable => write!(f, "could not recover format info"),
            QrError::VersionInfoUnrecoverable => write!(f, "could not recover version info"),
            QrError::FinderPatternNotFound => write!(f, "could not locate finder patterns"),
            QrError::HomographyFailed => write!(f, "could not fit a perspective transform"),
            QrError::InvalidImage => write!(f, "image is empty or unusable"),
            QrError::InvalidTextEncoding => write!(f, "decoded data is not valid text"),
        }
    }
}

impl std::error::Error for QrError {}
