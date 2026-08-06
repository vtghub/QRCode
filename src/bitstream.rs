//! MSB-first bit-level writer/reader used to assemble and parse the QR data
//! bitstream (mode indicators, character-count indicators, packed
//! numeric/alphanumeric/byte/kanji data).

#[derive(Debug, Default, Clone)]
pub struct BitWriter {
    bits: Vec<bool>,
}

impl BitWriter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.bits.len()
    }

    /// Push the low `count` bits of `value`, most-significant bit first.
    pub fn push_bits(&mut self, value: u32, count: u32) {
        debug_assert!(count <= 32);
        for i in (0..count).rev() {
            self.bits.push((value >> i) & 1 != 0);
        }
    }

    /// Pad with `false` bits until the length is a multiple of 8.
    pub fn pad_to_byte_boundary(&mut self) {
        while !self.bits.len().is_multiple_of(8) {
            self.bits.push(false);
        }
    }

    /// Append alternating `0xEC`/`0x11` pad bytes until `total_bytes` is reached.
    pub fn pad_with_alternating_bytes(&mut self, total_bytes: usize) {
        debug_assert_eq!(self.bits.len() % 8, 0);
        let mut toggle = true;
        while self.bits.len() / 8 < total_bytes {
            self.push_bits(if toggle { 0xEC } else { 0x11 }, 8);
            toggle = !toggle;
        }
    }

    pub fn into_bytes(self) -> Vec<u8> {
        debug_assert_eq!(self.bits.len() % 8, 0);
        self.bits
            .chunks(8)
            .map(|chunk| chunk.iter().fold(0u8, |acc, &b| (acc << 1) | b as u8))
            .collect()
    }
}

/// Reads bits MSB-first from a byte slice.
#[derive(Debug, Clone)]
pub struct BitReader<'a> {
    data: &'a [u8],
    pos: usize, // bit position
}

impl<'a> BitReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    pub fn bits_remaining(&self) -> usize {
        self.data.len() * 8 - self.pos
    }

    /// Current read position, in bits from the start of the stream.
    pub fn bit_position(&self) -> usize {
        self.pos
    }

    pub fn read_bit(&mut self) -> Option<bool> {
        if self.pos >= self.data.len() * 8 {
            return None;
        }
        let byte = self.data[self.pos / 8];
        let bit = (byte >> (7 - self.pos % 8)) & 1 != 0;
        self.pos += 1;
        Some(bit)
    }

    /// Read `count` bits (0-32) MSB-first into a `u32`.
    pub fn read_bits(&mut self, count: u32) -> Option<u32> {
        if count == 0 {
            return Some(0);
        }
        if self.bits_remaining() < count as usize {
            return None;
        }
        let mut value = 0u32;
        for _ in 0..count {
            value = (value << 1) | self.read_bit()? as u32;
        }
        Some(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_then_read_round_trips() {
        let mut w = BitWriter::new();
        w.push_bits(0b1011, 4);
        w.push_bits(0xFF, 8);
        w.push_bits(0, 3);
        w.pad_to_byte_boundary();
        let bytes = w.into_bytes();

        let mut r = BitReader::new(&bytes);
        assert_eq!(r.read_bits(4), Some(0b1011));
        assert_eq!(r.read_bits(8), Some(0xFF));
        assert_eq!(r.read_bits(3), Some(0));
    }

    #[test]
    fn pad_with_alternating_bytes_produces_ec_11_pattern() {
        let mut w = BitWriter::new();
        w.push_bits(0, 4);
        w.pad_to_byte_boundary();
        w.pad_with_alternating_bytes(4);
        assert_eq!(w.into_bytes(), vec![0x00, 0xEC, 0x11, 0xEC]);
    }

    #[test]
    fn read_bits_past_end_returns_none() {
        let mut r = BitReader::new(&[0xFF]);
        assert_eq!(r.read_bits(8), Some(0xFF));
        assert_eq!(r.read_bits(1), None);
    }
}
