//! Read format info / version info directly out of a raw module grid, at
//! the same fixed positions `matrix::draw_format_info`/`draw_version_info`
//! write them to. Both copies are attempted (the spec's redundancy exists
//! exactly so a decoder can recover from a damaged copy); BCH correction
//! inside `tables::decode_format_info`/`decode_version_info` handles up to
//! 3 bit errors within whichever copy is used.

use crate::error::QrError;
use crate::tables;
use crate::version::EcLevel;

fn get(grid: &[Vec<bool>], r: usize, c: usize) -> bool {
    grid[r][c]
}

/// Read and BCH-correct the 15-bit format info word, trying copy 1 (around
/// the top-left finder pattern) then copy 2 (split across the bottom-left
/// column and top-right row) if the first is unrecoverable. The returned
/// `u8` is which copy was actually used (1 or 2), for callers that want to
/// explain the decode (e.g. the web UI's step-by-step trace).
pub fn read_format_info(grid: &[Vec<bool>], size: usize) -> Result<(EcLevel, u8, u8), QrError> {
    let mut copy1 = 0u16;
    for i in 0..6u32 {
        copy1 |= (get(grid, 8, i as usize) as u16) << i;
    }
    copy1 |= (get(grid, 8, 7) as u16) << 6;
    copy1 |= (get(grid, 8, 8) as u16) << 7;
    copy1 |= (get(grid, 7, 8) as u16) << 8;
    for i in 9..15u32 {
        copy1 |= (get(grid, (14 - i) as usize, 8) as u16) << i;
    }
    if let Some((level, mask)) = tables::decode_format_info(copy1) {
        return Ok((level, mask, 1));
    }

    let mut copy2 = 0u16;
    for i in 0..7u32 {
        copy2 |= (get(grid, size - 1 - i as usize, 8) as u16) << i;
    }
    for i in 7..15u32 {
        copy2 |= (get(grid, 8, size - 15 + i as usize) as u16) << i;
    }
    tables::decode_format_info(copy2)
        .map(|(level, mask)| (level, mask, 2))
        .ok_or(QrError::FormatInfoUnrecoverable)
}

/// Read and BCH-correct the 18-bit version info word (versions 7-40 only),
/// trying the bottom-left block then the mirrored top-right block.
///
/// Only used by the image-decode path (`decode_image`'s version
/// cross-check) — `decode_matrix` trusts the grid's own dimensions for
/// version instead, since it's given an already-known-good grid.
#[cfg(feature = "image-io")]
pub fn read_version_info(grid: &[Vec<bool>], size: usize) -> Result<u8, QrError> {
    let read_block = |transpose: bool| -> u32 {
        let mut bits = 0u32;
        for i in 0..18u32 {
            let a = size - 11 + (i % 3) as usize;
            let b = (i / 3) as usize;
            let bit = if transpose {
                get(grid, b, a)
            } else {
                get(grid, a, b)
            };
            bits |= (bit as u32) << i;
        }
        bits
    };

    if let Some(v) = tables::decode_version_info(read_block(false)) {
        return Ok(v);
    }
    tables::decode_version_info(read_block(true)).ok_or(QrError::VersionInfoUnrecoverable)
}
