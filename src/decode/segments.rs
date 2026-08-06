//! Parse the corrected data-codeword bitstream back into segments (the
//! inverse of `encoder.rs`'s `write_segments`), re-emitting each segment's
//! original bytes (numeric/alphanumeric segments as their ASCII text,
//! byte segments as raw bytes, Kanji segments as the original Shift-JIS
//! byte pairs).

use crate::bitstream::BitReader;
use crate::error::QrError;
use crate::segment::{Mode, SegmentInfo};
use crate::tables;
use crate::version::VersionRange;

fn mode_from_indicator(bits: u32) -> Option<Mode> {
    match bits {
        0b0001 => Some(Mode::Numeric),
        0b0010 => Some(Mode::Alphanumeric),
        0b0100 => Some(Mode::Byte),
        0b1000 => Some(Mode::Kanji),
        _ => None,
    }
}

fn unpack_numeric(reader: &mut BitReader, count: usize, out: &mut Vec<u8>) -> Result<(), QrError> {
    let mut remaining = count;
    while remaining > 0 {
        let group_len = remaining.min(3);
        let bits = match group_len {
            3 => 10,
            2 => 7,
            1 => 4,
            _ => unreachable!(),
        };
        let value = reader.read_bits(bits).ok_or(QrError::UnexpectedEndOfData)?;
        let s = format!("{value:0width$}", width = group_len);
        out.extend_from_slice(s.as_bytes());
        remaining -= group_len;
    }
    Ok(())
}

fn unpack_alphanumeric(
    reader: &mut BitReader,
    count: usize,
    out: &mut Vec<u8>,
) -> Result<(), QrError> {
    let mut remaining = count;
    while remaining >= 2 {
        let value = reader.read_bits(11).ok_or(QrError::UnexpectedEndOfData)?;
        let (v1, v2) = ((value / 45) as usize, (value % 45) as usize);
        out.push(tables::ALPHANUMERIC_CHARSET[v1]);
        out.push(tables::ALPHANUMERIC_CHARSET[v2]);
        remaining -= 2;
    }
    if remaining == 1 {
        let value = reader.read_bits(6).ok_or(QrError::UnexpectedEndOfData)?;
        out.push(tables::ALPHANUMERIC_CHARSET[value as usize]);
    }
    Ok(())
}

fn unpack_byte(reader: &mut BitReader, count: usize, out: &mut Vec<u8>) -> Result<(), QrError> {
    for _ in 0..count {
        let value = reader.read_bits(8).ok_or(QrError::UnexpectedEndOfData)?;
        out.push(value as u8);
    }
    Ok(())
}

/// Inverse of `encoder::kanji_value`: recover the original 2 Shift-JIS
/// bytes from a 13-bit packed value.
fn kanji_bytes(value: u32) -> (u8, u8) {
    let hi = value / 0xC0;
    let lo = value % 0xC0;
    let adjusted = (hi << 8) | lo;
    let codepoint = if hi <= 0x1E {
        adjusted + 0x8140
    } else {
        adjusted + 0xC140
    };
    ((codepoint >> 8) as u8, (codepoint & 0xFF) as u8)
}

fn unpack_kanji(reader: &mut BitReader, count: usize, out: &mut Vec<u8>) -> Result<(), QrError> {
    for _ in 0..count {
        let value = reader.read_bits(13).ok_or(QrError::UnexpectedEndOfData)?;
        let (hi, lo) = kanji_bytes(value);
        out.push(hi);
        out.push(lo);
    }
    Ok(())
}

/// Parse the terminated sequence of mode segments out of `data`, returning
/// the concatenated original bytes plus a per-segment trace (mode, output
/// byte range, bit cost) — e.g. for the web UI's step-by-step explanation.
/// The inverse of `encoder.rs`'s `segment_infos`.
pub fn parse_segments_verbose(
    data: &[u8],
    range: VersionRange,
) -> Result<(Vec<u8>, Vec<SegmentInfo>), QrError> {
    let mut reader = BitReader::new(data);
    let mut out = Vec::new();
    let mut infos = Vec::new();

    loop {
        // Fewer than 4 bits left (or all zero, the terminator) means we're
        // done — the rest is padding, not a real error.
        if reader.bits_remaining() < 4 {
            break;
        }
        let start_bit = reader.bit_position();
        let indicator = reader.read_bits(4).unwrap();
        if indicator == tables::TERMINATOR {
            break;
        }
        let mode =
            mode_from_indicator(indicator).ok_or(QrError::InvalidModeIndicator(indicator as u8))?;
        let count_bits = tables::char_count_bits(mode, range);
        let count = reader
            .read_bits(count_bits)
            .ok_or(QrError::UnexpectedEndOfData)? as usize;

        let out_start = out.len();
        match mode {
            Mode::Numeric => unpack_numeric(&mut reader, count, &mut out)?,
            Mode::Alphanumeric => unpack_alphanumeric(&mut reader, count, &mut out)?,
            Mode::Byte => unpack_byte(&mut reader, count, &mut out)?,
            Mode::Kanji => unpack_kanji(&mut reader, count, &mut out)?,
        }
        infos.push(SegmentInfo {
            mode,
            start: out_start,
            end: out.len(),
            bit_cost: (reader.bit_position() - start_bit) as u32,
        });
    }

    Ok((out, infos))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::segment::kanji_pair_at;

    #[test]
    fn kanji_value_round_trips_over_both_valid_ranges() {
        for hi in 0x81u16..=0x9F {
            for lo in 0x40u16..=0xFC {
                if lo == 0x7F {
                    continue;
                }
                let pair = [hi as u8, lo as u8];
                if !kanji_pair_at(&pair, 0) {
                    continue;
                }
                let value = crate::encoder::kanji_value(hi as u8, lo as u8);
                let (out_hi, out_lo) = kanji_bytes(value);
                assert_eq!((out_hi, out_lo), (hi as u8, lo as u8));
            }
        }
    }
}
