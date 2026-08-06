//! Decoding: turn a module grid (or, once `binarize`/`finder`/`perspective`
//! land, a real image) back into the original bytes.
//!
//! `decode_matrix` is the fast path — a clean, already-sampled grid, no
//! image geometry involved — and deliberately isolates the
//! bitstream/Reed-Solomon/segment-parsing pipeline from the harder
//! image-decoding problem, so bugs in one don't get confused with the other.

mod format_version;
mod segments;

use crate::encoder;
use crate::error::QrError;
use crate::mask;
use crate::matrix::Matrix;
use crate::reed_solomon;
use crate::tables;
use crate::version::{EcLevel, Version};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedQr {
    pub version: Version,
    pub level: EcLevel,
    pub mask: u8,
    pub data: Vec<u8>,
}

fn version_from_grid_size(size: usize) -> Result<Version, QrError> {
    if size < 21 || !(size - 17).is_multiple_of(4) {
        return Err(QrError::InvalidImage);
    }
    let v = (size - 17) / 4;
    if !(1..=40).contains(&v) {
        return Err(QrError::InvalidImage);
    }
    Version::new(v as u8)
}

/// Split `bytes` (as produced by `encoder::interleave`) back into per-block
/// byte sequences, given each block's expected length.
fn deinterleave(bytes: &[u8], block_lens: &[usize]) -> Vec<Vec<u8>> {
    let mut blocks: Vec<Vec<u8>> = block_lens
        .iter()
        .map(|&len| Vec::with_capacity(len))
        .collect();
    let max_len = block_lens.iter().copied().max().unwrap_or(0);
    let mut iter = bytes.iter();
    for j in 0..max_len {
        for (b, &len) in block_lens.iter().enumerate() {
            if j < len {
                blocks[b].push(*iter.next().expect("byte count matches block_lens sum"));
            }
        }
    }
    blocks
}

/// Error-correct the interleaved codeword stream: de-interleave into RS
/// blocks (data half using the version/level's actual block-length split,
/// EC half uniform), correct each block, and concatenate the corrected data
/// portions back into one codeword sequence.
fn error_correct_codewords(
    version: Version,
    level: EcLevel,
    all_bytes: &[u8],
) -> Result<Vec<u8>, QrError> {
    let data_lens = encoder::block_data_lengths(version, level);
    let num_blocks = data_lens.len();
    let ec_len = tables::ec_codewords_per_block(version, level);
    let total_data: usize = data_lens.iter().sum();

    let (data_part, ec_part) = all_bytes.split_at(total_data);
    let data_blocks = deinterleave(data_part, &data_lens);
    let ec_blocks = deinterleave(ec_part, &vec![ec_len; num_blocks]);

    let mut corrected = Vec::with_capacity(total_data);
    for (data_block, ec_block) in data_blocks.into_iter().zip(ec_blocks) {
        let mut codeword: Vec<u8> = data_block;
        codeword.extend(ec_block);
        reed_solomon::correct(&mut codeword, ec_len)?;
        codeword.truncate(codeword.len() - ec_len);
        corrected.extend(codeword);
    }
    Ok(corrected)
}

/// Decode an already-sampled boolean module grid (`true` = dark), e.g. one
/// produced by `QrCode::to_matrix()`. This is the fast path used for
/// round-trip testing and for callers that already have a clean bitmap.
/// Image decoding (`decode_image`/`decode_file`/`decode_bytes`, behind the
/// `image-io` feature) lands in Phase 7 and defers to this function for
/// everything past grid sampling.
pub fn decode_matrix(grid: &[Vec<bool>]) -> Result<DecodedQr, QrError> {
    let size = grid.len();
    if size == 0 || grid.iter().any(|row| row.len() != size) {
        return Err(QrError::InvalidImage);
    }
    let version = version_from_grid_size(size)?;
    let (level, mask_id) = format_version::read_format_info(grid, size)?;

    let mut m = Matrix::new(version);
    m.draw_function_patterns();
    m.reserve_format_and_version_areas();
    for (r, row) in grid.iter().enumerate() {
        for (c, &dark) in row.iter().enumerate() {
            if !m.is_function(r, c) {
                m.set(r, c, dark);
            }
        }
    }

    mask::apply_mask(&mut m, mask_id); // XOR is its own inverse: this unmasks.
    let all_bits = m.read_data_bits();

    let total_codewords = tables::total_codewords(version);
    let codeword_bits = &all_bits[..total_codewords * 8];
    let all_bytes: Vec<u8> = codeword_bits
        .chunks(8)
        .map(|c| c.iter().fold(0u8, |acc, &b| (acc << 1) | b as u8))
        .collect();

    let corrected = error_correct_codewords(version, level, &all_bytes)?;
    let data = segments::parse_segments(&corrected, version.range())?;

    Ok(DecodedQr {
        version,
        level,
        mask: mask_id,
        data,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::qrcode::QrCode;

    #[test]
    fn round_trips_through_encode_then_decode_matrix() {
        let inputs: &[&[u8]] = &[
            b"HELLO WORLD",
            b"0123456789",
            b"the quick brown fox jumps over the lazy dog 1234567890 !@#$",
            b"",
            b"A",
        ];
        for &data in inputs {
            for &level in &EcLevel::ALL {
                let qr = QrCode::encode(data, level).unwrap();
                let decoded = decode_matrix(&qr.to_matrix()).unwrap();
                assert_eq!(decoded.data, data, "level={level:?} data={data:?}");
                assert_eq!(decoded.version, qr.version());
                assert_eq!(decoded.level, level);
                assert_eq!(decoded.mask, qr.mask());
            }
        }
    }

    #[test]
    fn round_trips_across_every_version_and_level() {
        // Exercise version-range boundaries (9->10, 26->27) explicitly, plus
        // every version overall, across all 4 EC levels: this is the
        // strongest single correctness signal for the whole pipeline (
        // segmentation, RS block split/interleave, matrix placement, mask
        // selection, and their exact inverses on decode all have to agree).
        for v in 1..=40u8 {
            let version = Version::new(v).unwrap();
            for &level in &EcLevel::ALL {
                let capacity_bytes = tables::total_data_codewords(version, level);
                let overhead_bits =
                    4 + tables::char_count_bits(crate::segment::Mode::Byte, version.range());
                let max_bytes = ((capacity_bytes * 8).saturating_sub(overhead_bits as usize)) / 8;
                if max_bytes == 0 {
                    continue;
                }
                // Varied, not-all-identical payload so byte/numeric/alnum
                // segmentation logic all get exercised somewhere in the run.
                let data: Vec<u8> = (0..max_bytes).map(|i| b"Ab3 "[i % 4]).collect();
                let qr = QrCode::encode_with_min_version(&data, level, Version::new(1).unwrap())
                    .unwrap_or_else(|e| panic!("v{v} {level:?} encode failed: {e}"));
                let decoded = decode_matrix(&qr.to_matrix())
                    .unwrap_or_else(|e| panic!("v{v} {level:?} decode failed: {e}"));
                assert_eq!(decoded.data, data, "v{v} {level:?}");
            }
        }
    }

    #[test]
    fn corrupted_codewords_within_ec_capacity_still_decode_correctly() {
        let qr = QrCode::encode(b"ERROR CORRECTION TEST 1234567890", EcLevel::High).unwrap();
        let mut grid = qr.to_matrix();
        // Flip a data module (not a function pattern module) to simulate
        // real-world damage; High EC level should absorb this.
        let mut flipped = 0;
        'outer: for (r, row) in grid.iter_mut().enumerate().skip(8) {
            for (c, cell) in row.iter_mut().enumerate().skip(8) {
                // Skip the format/version reserved corridors near row/col 8
                // by starting well inside the data area; flip a handful of
                // scattered bits.
                if (r + c) % 17 == 0 {
                    *cell = !*cell;
                    flipped += 1;
                    if flipped >= 4 {
                        break 'outer;
                    }
                }
            }
        }
        let decoded = decode_matrix(&grid).unwrap();
        assert_eq!(decoded.data, b"ERROR CORRECTION TEST 1234567890");
    }

    #[test]
    fn wrong_size_grid_is_rejected() {
        let grid = vec![vec![false; 22]; 22]; // not a valid 17+4v size
        assert_eq!(decode_matrix(&grid), Err(QrError::InvalidImage));
    }
}
