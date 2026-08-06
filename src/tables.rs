//! ISO/IEC 18004 constant tables and small closed-form formulas.
//!
//! These are spec-mandated constants (not creative expression — every
//! conformant QR implementation reproduces the same numbers), independently
//! cross-checked in this module's tests against ISO/IEC 18004 Annex I's
//! worked example (version 1, all four EC levels) and against the
//! `get_num_raw_data_modules`/`get_alignment_pattern_positions` closed forms,
//! which are themselves verified against the same worked example and against
//! well-known reference points (e.g. version 2's single alignment pattern at
//! module (18,18); version 40-L's famous 2953-byte-character capacity).

use crate::version::{EcLevel, Version};

/// EC codewords per block, indexed `[level.table_index()][version]`
/// (index 0 unused). Spec Table 9.
const ECC_CODEWORDS_PER_BLOCK: [[i16; 41]; 4] = [
    [
        -1, 7, 10, 15, 20, 26, 18, 20, 24, 30, 18, 20, 24, 26, 30, 22, 24, 28, 30, 28, 28, 28, 28,
        30, 30, 26, 28, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
    ],
    [
        -1, 10, 16, 26, 18, 24, 16, 18, 22, 22, 26, 30, 22, 22, 24, 24, 28, 28, 26, 26, 26, 26, 28,
        28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28,
    ],
    [
        -1, 13, 22, 18, 26, 18, 24, 18, 22, 20, 24, 28, 26, 24, 20, 30, 24, 28, 28, 26, 30, 28, 30,
        30, 30, 30, 28, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
    ],
    [
        -1, 17, 28, 22, 16, 22, 28, 26, 26, 24, 28, 24, 28, 22, 24, 24, 30, 28, 28, 26, 28, 30, 24,
        30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
    ],
];

/// Number of EC blocks, indexed `[level.table_index()][version]` (index 0
/// unused). Spec Table 9.
const NUM_ERROR_CORRECTION_BLOCKS: [[i16; 41]; 4] = [
    [
        -1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 4, 4, 4, 4, 4, 6, 6, 6, 6, 7, 8, 8, 9, 9, 10, 12, 12, 12,
        13, 14, 15, 16, 17, 18, 19, 19, 20, 21, 22, 24, 25,
    ],
    [
        -1, 1, 1, 1, 2, 2, 4, 4, 4, 5, 5, 5, 8, 9, 9, 10, 10, 11, 13, 14, 16, 17, 17, 18, 20, 21,
        23, 25, 26, 28, 29, 31, 33, 35, 37, 38, 40, 43, 45, 47, 49,
    ],
    [
        -1, 1, 1, 2, 2, 4, 4, 6, 6, 8, 8, 8, 10, 12, 16, 12, 17, 16, 18, 21, 20, 23, 23, 25, 27,
        29, 34, 34, 35, 38, 40, 43, 45, 48, 51, 53, 56, 59, 62, 65, 68,
    ],
    [
        -1, 1, 1, 2, 4, 4, 4, 5, 6, 8, 8, 11, 11, 16, 16, 18, 16, 19, 21, 25, 25, 25, 34, 30, 32,
        35, 37, 40, 42, 45, 48, 51, 54, 57, 60, 63, 66, 70, 74, 77, 81,
    ],
];

pub fn ec_codewords_per_block(version: Version, level: EcLevel) -> usize {
    ECC_CODEWORDS_PER_BLOCK[level.table_index()][version.value() as usize] as usize
}

pub fn num_error_correction_blocks(version: Version, level: EcLevel) -> usize {
    NUM_ERROR_CORRECTION_BLOCKS[level.table_index()][version.value() as usize] as usize
}

/// Total raw data modules (bits) available for codewords + remainder bits,
/// i.e. symbol capacity minus every function pattern (finder+separators,
/// timing, alignment, format info, version info, dark module).
pub fn num_raw_data_modules(version: Version) -> usize {
    let ver = version.value() as i64;
    let mut result: i64 = (16 * ver + 128) * ver + 64;
    if ver >= 2 {
        let numalign = ver / 7 + 2;
        result -= (25 * numalign - 10) * numalign - 55;
        if ver >= 7 {
            result -= 36;
        }
    }
    result as usize
}

/// Total codewords (data + EC) available in this version's symbol. Any
/// leftover bits below a full byte (the "remainder bits" the spec has the
/// encoder pad with, versions where `num_raw_data_modules` isn't a multiple
/// of 8) are not part of any codeword.
pub fn total_codewords(version: Version) -> usize {
    num_raw_data_modules(version) / 8
}

/// Remainder bits: 0-7 unused bits after the last codeword, spec Table 1.
pub fn remainder_bits(version: Version) -> usize {
    num_raw_data_modules(version) % 8
}

pub fn total_data_codewords(version: Version, level: EcLevel) -> usize {
    total_codewords(version)
        - ec_codewords_per_block(version, level) * num_error_correction_blocks(version, level)
}

/// Ascending module-grid coordinates alignment pattern *centers* may appear
/// at, along one axis; the full set of alignment pattern centers is this
/// list's cartesian product with itself, minus the three positions that
/// overlap a finder pattern (handled by `matrix.rs`, not here).
pub fn alignment_pattern_positions(version: Version) -> Vec<i32> {
    let ver = version.value() as i32;
    if ver == 1 {
        return vec![];
    }
    let size = version.size() as i32;
    let numalign = ver / 7 + 2;
    let step = (ver * 8 + numalign * 3 + 5) / (numalign * 4 - 4) * 2;
    let mut result: Vec<i32> = (0..numalign - 1).map(|i| size - 7 - i * step).collect();
    result.push(6);
    result.reverse();
    result
}

// ---------------------------------------------------------------------
// Character-count-indicator bit widths (spec Table 3) and mode indicators
// (spec Table 2).
// ---------------------------------------------------------------------

use crate::segment::Mode;
use crate::version::VersionRange;

pub fn char_count_bits(mode: Mode, range: VersionRange) -> u32 {
    match (mode, range) {
        (Mode::Numeric, VersionRange::R1_9) => 10,
        (Mode::Numeric, VersionRange::R10_26) => 12,
        (Mode::Numeric, VersionRange::R27_40) => 14,
        (Mode::Alphanumeric, VersionRange::R1_9) => 9,
        (Mode::Alphanumeric, VersionRange::R10_26) => 11,
        (Mode::Alphanumeric, VersionRange::R27_40) => 13,
        (Mode::Byte, VersionRange::R1_9) => 8,
        (Mode::Byte, VersionRange::R10_26) => 16,
        (Mode::Byte, VersionRange::R27_40) => 16,
        (Mode::Kanji, VersionRange::R1_9) => 8,
        (Mode::Kanji, VersionRange::R10_26) => 10,
        (Mode::Kanji, VersionRange::R27_40) => 12,
    }
}

pub fn mode_indicator(mode: Mode) -> u32 {
    match mode {
        Mode::Numeric => 0b0001,
        Mode::Alphanumeric => 0b0010,
        Mode::Byte => 0b0100,
        Mode::Kanji => 0b1000,
    }
}

pub const TERMINATOR: u32 = 0b0000;

/// The 45-character alphanumeric-mode charset, index = code value.
pub const ALPHANUMERIC_CHARSET: &[u8; 45] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";

pub fn alphanumeric_value(c: u8) -> Option<u8> {
    ALPHANUMERIC_CHARSET
        .iter()
        .position(|&x| x == c)
        .map(|i| i as u8)
}

// ---------------------------------------------------------------------
// Format info (BCH(15,5)) and version info (BCH(18,6)).
// ---------------------------------------------------------------------

const FORMAT_GENERATOR: u32 = 0x537;
const FORMAT_MASK: u32 = 0x5412;
const VERSION_GENERATOR: u32 = 0x1F25;

/// Compute the 15-bit format info word for an EC level + mask pattern
/// (5 data bits: 2-bit EC level + 3-bit mask, BCH(15,5) with generator
/// `0x537`, then XOR-masked with `0x5412` so the all-L/mask-0 word is never
/// literally all-zero in the symbol).
pub fn format_info_bits(level: EcLevel, mask: u8) -> u16 {
    debug_assert!(mask < 8);
    let data: u32 = ((level.format_bits() as u32) << 3) | mask as u32;
    let mut rem: u32 = data;
    for _ in 0..10 {
        rem = (rem << 1) ^ ((rem >> 9) * FORMAT_GENERATOR);
    }
    (((data << 10) | rem) ^ FORMAT_MASK) as u16
}

/// Recover `(EcLevel, mask)` from a (possibly corrupted) 15-bit format info
/// word by finding the valid codeword at minimum Hamming distance. The
/// format-info code has minimum distance 7, so this exactly corrects up to
/// 3 bit errors; returns `None` if no valid codeword is within that.
pub fn decode_format_info(bits: u16) -> Option<(EcLevel, u8)> {
    let mut best: Option<(u32, EcLevel, u8)> = None;
    for &level in &EcLevel::ALL {
        for mask in 0..8u8 {
            let candidate = format_info_bits(level, mask);
            let dist = (candidate ^ bits).count_ones();
            if best.is_none_or(|(best_dist, _, _)| dist < best_dist) {
                best = Some((dist, level, mask));
            }
        }
    }
    best.and_then(|(dist, level, mask)| (dist <= 3).then_some((level, mask)))
}

/// Compute the 18-bit version info word for versions 7-40 (6 data bits =
/// version number, BCH(18,6) with generator `0x1F25`, no XOR mask).
pub fn version_info_bits(version: Version) -> u32 {
    let data = version.value() as u32;
    let mut rem: u32 = data;
    for _ in 0..12 {
        rem = (rem << 1) ^ ((rem >> 11) * VERSION_GENERATOR);
    }
    (data << 12) | rem
}

/// Recover a version number (7-40) from a (possibly corrupted) 18-bit
/// version info word by minimum Hamming distance. Minimum distance 8;
/// corrects up to 3 bit errors.
///
/// Used by the image-decode path's version cross-check
/// (`decode::format_version::read_version_info`) plus this crate's own
/// tests exercising the matrix's version-info placement independent of
/// image decoding — hence `cfg(any(test, ...))` rather than gating on the
/// `image-io` feature alone.
#[cfg(any(test, feature = "image-io"))]
pub fn decode_version_info(bits: u32) -> Option<u8> {
    let mut best: Option<(u32, u8)> = None;
    for v in 7..=40u8 {
        let version = Version::new(v).unwrap();
        let candidate = version_info_bits(version);
        let dist = (candidate ^ bits).count_ones();
        if best.is_none_or(|(best_dist, _)| dist < best_dist) {
            best = Some((dist, v));
        }
    }
    best.and_then(|(dist, v)| (dist <= 3).then_some(v))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_1_matches_iso_annex_i_all_levels() {
        let v1 = Version::new(1).unwrap();
        // (ec_per_block, num_blocks, total_data_codewords)
        let expected = [
            (EcLevel::Low, 7, 1, 19),
            (EcLevel::Medium, 10, 1, 16),
            (EcLevel::Quartile, 13, 1, 13),
            (EcLevel::High, 17, 1, 9),
        ];
        for (level, ec, blocks, data) in expected {
            assert_eq!(ec_codewords_per_block(v1, level), ec);
            assert_eq!(num_error_correction_blocks(v1, level), blocks);
            assert_eq!(total_data_codewords(v1, level), data);
        }
        assert_eq!(total_codewords(v1), 26);
    }

    #[test]
    fn total_codewords_matches_known_versions() {
        // Cross-checked against the get_num_raw_data_modules formula and
        // well-known reference points.
        let cases = [(1, 26), (2, 44), (3, 70), (7, 196), (10, 346), (40, 3706)];
        for (v, expected) in cases {
            assert_eq!(
                total_codewords(Version::new(v).unwrap()),
                expected,
                "version {v}"
            );
        }
    }

    #[test]
    fn version_40_l_matches_known_byte_capacity() {
        // Version 40-L's famous byte-mode capacity is 2953 characters.
        let v40 = Version::new(40).unwrap();
        let data_codewords = total_data_codewords(v40, EcLevel::Low);
        assert_eq!(data_codewords, 2956);
        let total_bits = data_codewords * 8;
        // mode indicator (4) + byte char-count-indicator for v27-40 (16)
        let overhead = 4 + 16;
        let byte_capacity = (total_bits - overhead) / 8;
        assert_eq!(byte_capacity, 2953);
    }

    #[test]
    fn every_version_level_block_split_is_self_consistent() {
        for v in Version::MIN..=Version::MAX {
            let version = Version::new(v).unwrap();
            let total = total_codewords(version);
            for &level in &EcLevel::ALL {
                let ec = ec_codewords_per_block(version, level);
                let blocks = num_error_correction_blocks(version, level);
                let data = total_data_codewords(version, level);
                assert!(
                    ec > 0 && blocks > 0,
                    "v{v} {level:?}: ec={ec} blocks={blocks}"
                );
                assert_eq!(
                    ec * blocks + data,
                    total,
                    "v{v} {level:?} doesn't sum to total"
                );
                assert!(
                    data >= blocks,
                    "v{v} {level:?}: fewer data codewords than blocks"
                );
            }
        }
    }

    #[test]
    fn alignment_pattern_position_known_cases() {
        assert_eq!(
            alignment_pattern_positions(Version::new(1).unwrap()),
            Vec::<i32>::new()
        );
        assert_eq!(
            alignment_pattern_positions(Version::new(2).unwrap()),
            vec![6, 18]
        );
        // Version 7 has alignment centers at {6, 22, 38}.
        assert_eq!(
            alignment_pattern_positions(Version::new(7).unwrap()),
            vec![6, 22, 38]
        );
    }

    #[test]
    fn format_info_round_trip_and_error_correction() {
        for &level in &EcLevel::ALL {
            for mask in 0..8u8 {
                let bits = format_info_bits(level, mask);
                assert_eq!(decode_format_info(bits), Some((level, mask)));
                for corrupt_bit in 0..15u16 {
                    let corrupted = bits ^ (1 << corrupt_bit);
                    assert_eq!(
                        decode_format_info(corrupted),
                        Some((level, mask)),
                        "single-bit corruption at bit {corrupt_bit} should be corrected"
                    );
                }
            }
        }
    }

    #[test]
    fn version_info_round_trip_and_error_correction() {
        for v in 7..=40u8 {
            let version = Version::new(v).unwrap();
            let bits = version_info_bits(version);
            assert_eq!(decode_version_info(bits), Some(v));
            for corrupt_bit in 0..18u32 {
                let corrupted = bits ^ (1 << corrupt_bit);
                assert_eq!(
                    decode_version_info(corrupted),
                    Some(v),
                    "single-bit corruption at bit {corrupt_bit} should be corrected"
                );
            }
        }
    }
}
