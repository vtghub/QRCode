//! Turns raw bytes into the final interleaved data-bit sequence a QR matrix
//! is built from: pick the smallest version that fits (auto-selecting, not
//! requiring the caller to guess), segment optimally, pack the bitstream,
//! pad, split into RS blocks, and interleave.

use crate::bitstream::BitWriter;
use crate::error::QrError;
use crate::reed_solomon;
use crate::segment::{self, Mode, Segment, SegmentInfo};
use crate::tables;
use crate::version::{EcLevel, Version, VersionRange};

#[derive(Debug)]
pub struct Encoded {
    pub version: Version,
    /// Exactly `tables::num_raw_data_modules(version)` bits: interleaved
    /// data+EC codewords followed by any remainder-bit padding.
    pub bits: Vec<bool>,
    /// The chosen segmentation, annotated with each segment's bit cost —
    /// same data the DP already computed, just retained for callers that
    /// want to explain the encoding (e.g. the web UI's step-by-step trace).
    pub segments: Vec<SegmentInfo>,
}

/// Pick the smallest version (starting from `min_version`) that fits `data`
/// at `level`, running the optimal-segmentation DP at most once per version
/// *range* (ranges are monotonic in version, so a single increasing scan
/// suffices — no separate fixed-point re-check is needed).
fn choose_version_and_segments(
    data: &[u8],
    level: EcLevel,
    min_version: Version,
) -> Result<(Version, Vec<Segment>), QrError> {
    let mut cached_range: Option<(VersionRange, u32, Vec<Segment>)> = None;

    for v in min_version.value()..=Version::MAX {
        let version = Version::new(v).unwrap();
        let range = version.range();

        if cached_range.as_ref().map(|(r, _, _)| *r) != Some(range) {
            let (bits, segments) = segment::optimal_segmentation(data, range);
            cached_range = Some((range, bits, segments));
        }
        let (_, total_bits, _) = cached_range.as_ref().unwrap();
        let capacity_bits = tables::total_data_codewords(version, level) * 8;
        if *total_bits as usize <= capacity_bits {
            let (_, _, segments) = cached_range.unwrap();
            return Ok((version, segments));
        }
    }
    Err(QrError::DataTooLong)
}

fn pack_numeric(writer: &mut BitWriter, chunk: &[u8]) {
    for group in chunk.chunks(3) {
        let value: u32 = group
            .iter()
            .fold(0u32, |acc, &b| acc * 10 + (b - b'0') as u32);
        let bits = match group.len() {
            3 => 10,
            2 => 7,
            1 => 4,
            _ => unreachable!(),
        };
        writer.push_bits(value, bits);
    }
}

fn pack_alphanumeric(writer: &mut BitWriter, chunk: &[u8]) {
    for pair in chunk.chunks(2) {
        if pair.len() == 2 {
            let v1 = tables::alphanumeric_value(pair[0]).unwrap() as u32;
            let v2 = tables::alphanumeric_value(pair[1]).unwrap() as u32;
            writer.push_bits(v1 * 45 + v2, 11);
        } else {
            let v = tables::alphanumeric_value(pair[0]).unwrap() as u32;
            writer.push_bits(v, 6);
        }
    }
}

fn pack_byte(writer: &mut BitWriter, chunk: &[u8]) {
    for &b in chunk {
        writer.push_bits(b as u32, 8);
    }
}

/// Spec Annex H's Shift-JIS-to-13-bit-code transform for one kanji pair.
pub(crate) fn kanji_value(hi: u8, lo: u8) -> u32 {
    let codepoint = ((hi as u32) << 8) | lo as u32;
    let adjusted = if codepoint <= 0x9FFC {
        codepoint - 0x8140
    } else {
        codepoint - 0xC140
    };
    ((adjusted >> 8) & 0xFF) * 0xC0 + (adjusted & 0xFF)
}

fn pack_kanji(writer: &mut BitWriter, chunk: &[u8]) {
    for pair in chunk.chunks(2) {
        writer.push_bits(kanji_value(pair[0], pair[1]), 13);
    }
}

fn char_count(mode: Mode, byte_len: usize) -> usize {
    if mode == Mode::Kanji {
        byte_len / 2
    } else {
        byte_len
    }
}

/// Annotate each chosen segment with its total bit cost (mode indicator +
/// char-count indicator + packed data) — the same quantities `write_segments`
/// computes while packing, retained here for trace/explain callers instead
/// of being thrown away.
fn segment_infos(data: &[u8], segments: &[Segment], range: VersionRange) -> Vec<SegmentInfo> {
    segments
        .iter()
        .map(|seg| {
            let chunk = &data[seg.start..seg.end];
            let cc = char_count(seg.mode, chunk.len());
            let bit_cost = 4
                + tables::char_count_bits(seg.mode, range)
                + segment::segment_data_bits(seg.mode, cc);
            SegmentInfo {
                mode: seg.mode,
                start: seg.start,
                end: seg.end,
                bit_cost,
            }
        })
        .collect()
}

fn write_segments(writer: &mut BitWriter, data: &[u8], segments: &[Segment], range: VersionRange) {
    for seg in segments {
        let chunk = &data[seg.start..seg.end];
        writer.push_bits(tables::mode_indicator(seg.mode), 4);
        writer.push_bits(
            char_count(seg.mode, chunk.len()) as u32,
            tables::char_count_bits(seg.mode, range),
        );
        match seg.mode {
            Mode::Numeric => pack_numeric(writer, chunk),
            Mode::Alphanumeric => pack_alphanumeric(writer, chunk),
            Mode::Byte => pack_byte(writer, chunk),
            Mode::Kanji => pack_kanji(writer, chunk),
        }
    }
}

/// Split `data` codewords across `num_blocks` blocks as evenly as the spec
/// requires: extra codewords (if any) go one-each to the trailing blocks
/// ("group 2"), so block lengths differ by at most 1.
fn split_into_blocks(data: &[u8], num_blocks: usize) -> Vec<&[u8]> {
    let base_len = data.len() / num_blocks;
    let num_long_blocks = data.len() % num_blocks; // "group 2": get base_len + 1
    let num_short_blocks = num_blocks - num_long_blocks;
    let mut blocks = Vec::with_capacity(num_blocks);
    let mut offset = 0;
    for _ in 0..num_short_blocks {
        blocks.push(&data[offset..offset + base_len]);
        offset += base_len;
    }
    for _ in 0..num_long_blocks {
        blocks.push(&data[offset..offset + base_len + 1]);
        offset += base_len + 1;
    }
    blocks
}

/// The per-block data-codeword lengths `split_into_blocks` would produce for
/// this version/level (group 1 blocks, then group 2 blocks — each one
/// codeword longer). Exposed for `decode/mod.rs` to mirror when
/// de-interleaving, so the two directions can't silently drift apart.
pub(crate) fn block_data_lengths(version: Version, level: EcLevel) -> Vec<usize> {
    let num_blocks = tables::num_error_correction_blocks(version, level);
    let total_data = tables::total_data_codewords(version, level);
    let base_len = total_data / num_blocks;
    let num_long_blocks = total_data % num_blocks;
    let num_short_blocks = num_blocks - num_long_blocks;
    std::iter::repeat_n(base_len, num_short_blocks)
        .chain(std::iter::repeat_n(base_len + 1, num_long_blocks))
        .collect()
}

fn interleave(blocks: &[&[u8]]) -> Vec<u8> {
    let max_len = blocks.iter().map(|b| b.len()).max().unwrap_or(0);
    let mut out = Vec::with_capacity(blocks.iter().map(|b| b.len()).sum());
    for j in 0..max_len {
        for block in blocks {
            if let Some(&byte) = block.get(j) {
                out.push(byte);
            }
        }
    }
    out
}

/// Encode `data` (raw bytes; see `segment::kanji_pair_at` for how Kanji-mode
/// eligibility works) at the given EC level, auto-selecting the smallest
/// version `>= min_version` that fits.
pub fn encode(data: &[u8], level: EcLevel, min_version: Version) -> Result<Encoded, QrError> {
    let (version, segments) = choose_version_and_segments(data, level, min_version)?;
    let range = version.range();
    let segment_trace = segment_infos(data, &segments, range);

    let mut writer = BitWriter::new();
    write_segments(&mut writer, data, &segments, range);

    let capacity_bits = tables::total_data_codewords(version, level) * 8;
    debug_assert!(writer.len() <= capacity_bits);

    // Terminator: up to 4 zero bits, but only as many as fit.
    let terminator_len = (capacity_bits - writer.len()).min(4);
    writer.push_bits(0, terminator_len as u32);
    writer.pad_to_byte_boundary();
    writer.pad_with_alternating_bytes(capacity_bits / 8);

    let all_data_codewords = writer.into_bytes();

    let num_blocks = tables::num_error_correction_blocks(version, level);
    let ec_len = tables::ec_codewords_per_block(version, level);
    let data_blocks = split_into_blocks(&all_data_codewords, num_blocks);

    let ec_blocks: Vec<Vec<u8>> = data_blocks
        .iter()
        .map(|b| reed_solomon::encode(b, ec_len))
        .collect();

    let mut final_bytes = interleave(&data_blocks);
    let ec_block_refs: Vec<&[u8]> = ec_blocks.iter().map(|b| b.as_slice()).collect();
    final_bytes.extend(interleave(&ec_block_refs));

    let mut bits: Vec<bool> = Vec::with_capacity(tables::num_raw_data_modules(version));
    for byte in final_bytes {
        for i in (0..8).rev() {
            bits.push((byte >> i) & 1 != 0);
        }
    }
    bits.extend(std::iter::repeat_n(false, tables::remainder_bits(version)));
    debug_assert_eq!(bits.len(), tables::num_raw_data_modules(version));

    Ok(Encoded {
        version,
        bits,
        segments: segment_trace,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_iso_annex_i_interleaved_codewords() {
        // ISO/IEC 18004 Annex I: "01234567", version 1-M has a single block
        // (no interleaving needed), so the final codeword sequence is just
        // data codewords followed by EC codewords.
        let encoded = encode(b"01234567", EcLevel::Medium, Version::new(1).unwrap()).unwrap();
        assert_eq!(encoded.version.value(), 1);

        let expected_data: [u8; 16] = [
            0x10, 0x20, 0x0C, 0x56, 0x61, 0x80, 0xEC, 0x11, 0xEC, 0x11, 0xEC, 0x11, 0xEC, 0x11,
            0xEC, 0x11,
        ];
        let expected_ec: [u8; 10] = [0xA5, 0x24, 0xD4, 0xC1, 0xED, 0x36, 0xC7, 0x87, 0x2C, 0x55];

        let bytes: Vec<u8> = encoded
            .bits
            .chunks(8)
            .map(|c| c.iter().fold(0u8, |acc, &b| (acc << 1) | b as u8))
            .collect();
        assert_eq!(&bytes[..16], &expected_data[..]);
        assert_eq!(&bytes[16..26], &expected_ec[..]);
        // Version 1 has 0 remainder bits.
        assert_eq!(encoded.bits.len(), 26 * 8);
    }

    #[test]
    fn auto_selects_smallest_fitting_version() {
        let encoded = encode(b"HELLO", EcLevel::Low, Version::new(1).unwrap()).unwrap();
        assert_eq!(encoded.version.value(), 1);
    }

    #[test]
    fn data_too_long_for_any_version_is_an_error() {
        let data = vec![b'A'; 10_000];
        let err = encode(&data, EcLevel::High, Version::new(1).unwrap()).unwrap_err();
        assert_eq!(err, QrError::DataTooLong);
    }

    #[test]
    fn split_into_blocks_matches_spec_group_convention() {
        // 5 data codewords across 2 blocks -> group1 gets 2, group2 gets 3
        // (extra codewords go to the *trailing* blocks).
        let data: Vec<u8> = (0..5).collect();
        let blocks = split_into_blocks(&data, 2);
        assert_eq!(blocks[0], &[0, 1]);
        assert_eq!(blocks[1], &[2, 3, 4]);
    }

    #[test]
    fn interleave_reads_one_codeword_per_block_in_round_robin() {
        let a = [1u8, 2, 3];
        let b = [10u8, 20];
        let blocks: Vec<&[u8]> = vec![&a, &b];
        assert_eq!(interleave(&blocks), vec![1, 10, 2, 20, 3]);
    }

    #[test]
    fn every_version_and_level_can_encode_near_capacity_data() {
        for v in 1..=40u8 {
            let version = Version::new(v).unwrap();
            for &level in &EcLevel::ALL {
                let capacity_bytes = tables::total_data_codewords(version, level);
                // Byte-mode overhead: 4-bit mode + char-count-indicator bits.
                let overhead_bits = 4 + tables::char_count_bits(Mode::Byte, version.range());
                let max_bytes = ((capacity_bytes * 8).saturating_sub(overhead_bits as usize)) / 8;
                if max_bytes == 0 {
                    continue;
                }
                let data = vec![b'A'; max_bytes];
                let encoded = encode(&data, level, Version::new(1).unwrap()).unwrap_or_else(|e| {
                    panic!("v{v} {level:?} failed to encode near-capacity data: {e}")
                });
                assert!(
                    encoded.version.value() <= v,
                    "v{v} {level:?}: expected <= v{v}, got v{}",
                    encoded.version.value()
                );
            }
        }
    }
}
