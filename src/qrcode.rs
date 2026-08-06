//! Public `QrCode` type: ties the encoder, matrix construction, and mask
//! selection together into a finished symbol.

use crate::encoder;
use crate::error::QrError;
use crate::mask;
use crate::matrix::Matrix;
use crate::tables;
use crate::version::{EcLevel, Version};

#[derive(Debug, Clone)]
pub struct QrCode {
    matrix: Matrix,
    level: EcLevel,
    mask: u8,
}

impl QrCode {
    /// Encode `data`, auto-selecting the smallest version (1-40) that fits
    /// at `level`.
    pub fn encode(data: &[u8], level: EcLevel) -> Result<Self, QrError> {
        Self::encode_with_min_version(data, level, Version::new(1).unwrap())
    }

    /// Like [`encode`](Self::encode), but never picks a version smaller
    /// than `min_version`.
    pub fn encode_with_min_version(
        data: &[u8],
        level: EcLevel,
        min_version: Version,
    ) -> Result<Self, QrError> {
        let encoded = encoder::encode(data, level, min_version)?;

        let mut matrix = Matrix::new(encoded.version);
        matrix.draw_function_patterns();
        matrix.reserve_format_and_version_areas();
        matrix.place_data_bits(&encoded.bits);

        let mask = mask::choose_and_apply_best_mask(&mut matrix);

        matrix.draw_format_info(tables::format_info_bits(level, mask));
        if encoded.version.value() >= 7 {
            matrix.draw_version_info(tables::version_info_bits(encoded.version));
        }

        Ok(QrCode {
            matrix,
            level,
            mask,
        })
    }

    pub fn version(&self) -> Version {
        self.matrix.version()
    }

    pub fn level(&self) -> EcLevel {
        self.level
    }

    /// The mask pattern (0-7) chosen for this symbol.
    pub fn mask(&self) -> u8 {
        self.mask
    }

    pub fn size(&self) -> usize {
        self.matrix.size()
    }

    pub fn is_dark(&self, row: usize, col: usize) -> bool {
        self.matrix.get(row, col)
    }

    /// The finished symbol as a `size x size` grid, `true` = dark module.
    pub fn to_matrix(&self) -> Vec<Vec<bool>> {
        let size = self.size();
        (0..size)
            .map(|r| (0..size).map(|c| self.is_dark(r, c)).collect())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_info_round_trips_through_the_matrix() {
        for v in [1u8, 6, 7, 40] {
            let version = Version::new(v).unwrap();
            let qr = QrCode::encode_with_min_version(b"HELLO WORLD", EcLevel::Quartile, version)
                .unwrap();
            // Read back both copies of format info directly from the matrix
            // and confirm they decode to this symbol's actual level/mask.
            let size = qr.size();
            let mut bits1 = 0u16;
            for i in 0..6 {
                bits1 |= (qr.is_dark(8, i) as u16) << i;
            }
            bits1 |= (qr.is_dark(8, 7) as u16) << 6;
            bits1 |= (qr.is_dark(8, 8) as u16) << 7;
            bits1 |= (qr.is_dark(7, 8) as u16) << 8;
            for i in 9..15u32 {
                bits1 |= (qr.is_dark(14 - i as usize, 8) as u16) << i;
            }
            assert_eq!(
                tables::decode_format_info(bits1),
                Some((qr.level(), qr.mask()))
            );

            let mut bits2 = 0u16;
            for i in 0..7u32 {
                bits2 |= (qr.is_dark(size - 1 - i as usize, 8) as u16) << i;
            }
            for i in 7..15u32 {
                bits2 |= (qr.is_dark(8, size - 15 + i as usize) as u16) << i;
            }
            assert_eq!(
                tables::decode_format_info(bits2),
                Some((qr.level(), qr.mask()))
            );
        }
    }

    #[test]
    fn version_info_round_trips_through_the_matrix_for_large_versions() {
        for v in [7u8, 15, 40] {
            let version = Version::new(v).unwrap();
            let qr = QrCode::encode_with_min_version(b"x", EcLevel::Low, version).unwrap();
            let size = qr.size();
            let mut bits = 0u32;
            for i in 0..18u32 {
                let a = size - 11 + (i % 3) as usize;
                let b = (i / 3) as usize;
                bits |= (qr.is_dark(a, b) as u32) << i;
            }
            assert_eq!(tables::decode_version_info(bits), Some(v));
        }
    }

    #[test]
    fn chosen_mask_is_never_worse_than_a_hardcoded_mask_zero() {
        // The whole point of trying all 8 masks: verify it actually beats
        // (or ties) always using mask 0, unlike a naive encoder.
        use crate::mask::{apply_mask, penalty_score};
        let data = b"THE QUICK BROWN FOX JUMPS OVER THE LAZY DOG 1234567890";
        let level = EcLevel::Medium;
        let encoded = encoder::encode(data, level, Version::new(1).unwrap()).unwrap();

        let mut mask0 = Matrix::new(encoded.version);
        mask0.draw_function_patterns();
        mask0.reserve_format_and_version_areas();
        mask0.place_data_bits(&encoded.bits);
        apply_mask(&mut mask0, 0);
        let mask0_penalty = penalty_score(&mask0);

        let qr = QrCode::encode_with_min_version(data, level, Version::new(1).unwrap()).unwrap();
        let mut chosen = Matrix::new(encoded.version);
        chosen.draw_function_patterns();
        chosen.reserve_format_and_version_areas();
        chosen.place_data_bits(&encoded.bits);
        apply_mask(&mut chosen, qr.mask());
        let chosen_penalty = penalty_score(&chosen);

        assert!(chosen_penalty <= mask0_penalty);
    }
}
