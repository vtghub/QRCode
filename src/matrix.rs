//! The QR module grid: fixed function-pattern placement (finder patterns,
//! separators, timing patterns, alignment patterns, dark module, and the
//! reserved format-/version-info areas) plus the zigzag data-module
//! traversal order.
//!
//! `data_module_positions` is deliberately the *only* place that order is
//! defined — both the encoder's writer and the decoder's reader call it, so
//! the traversal can't silently drift between the two directions.

use crate::version::Version;

#[derive(Debug, Clone)]
pub struct Matrix {
    version: Version,
    size: usize,
    modules: Vec<bool>,
    is_function: Vec<bool>,
}

impl Matrix {
    pub fn new(version: Version) -> Self {
        let size = version.size();
        Matrix {
            version,
            size,
            modules: vec![false; size * size],
            is_function: vec![false; size * size],
        }
    }

    pub fn version(&self) -> Version {
        self.version
    }

    pub fn size(&self) -> usize {
        self.size
    }

    fn idx(&self, row: usize, col: usize) -> usize {
        row * self.size + col
    }

    pub fn get(&self, row: usize, col: usize) -> bool {
        self.modules[self.idx(row, col)]
    }

    pub fn is_function(&self, row: usize, col: usize) -> bool {
        self.is_function[self.idx(row, col)]
    }

    pub fn set(&mut self, row: usize, col: usize, dark: bool) {
        let i = self.idx(row, col);
        self.modules[i] = dark;
    }

    fn set_function(&mut self, row: usize, col: usize, dark: bool) {
        let i = self.idx(row, col);
        self.modules[i] = dark;
        self.is_function[i] = true;
    }

    /// Draw all version-dependent fixed function patterns (everything
    /// except format/version info, which depend on the chosen mask and are
    /// handled separately since encode tries multiple masks before fixing
    /// one). Must be called before `reserve_format_and_version_areas` and
    /// before any data placement.
    pub fn draw_function_patterns(&mut self) {
        self.draw_finder_pattern(0, 0);
        self.draw_finder_pattern(0, self.size - 7);
        self.draw_finder_pattern(self.size - 7, 0);
        self.draw_timing_patterns();
        self.draw_alignment_patterns();
        // Dark module: always dark, position depends only on version.
        self.set_function(self.size - 8, 8, true);
    }

    fn draw_finder_pattern(&mut self, top: usize, left: usize) {
        for dr in -1i32..=7 {
            for dc in -1i32..=7 {
                let r = top as i32 + dr;
                let c = left as i32 + dc;
                if r < 0 || c < 0 || r as usize >= self.size || c as usize >= self.size {
                    continue;
                }
                let dark = if (0..=6).contains(&dr) && (0..=6).contains(&dc) {
                    // Concentric rings: dark border, light ring, dark 3x3 core.
                    let dist = dr.min(6 - dr).min(dc).min(6 - dc);
                    dist != 1
                } else {
                    false // 1-module light separator around the 7x7 pattern
                };
                self.set_function(r as usize, c as usize, dark);
            }
        }
    }

    fn draw_alignment_pattern(&mut self, center_row: usize, center_col: usize) {
        for dr in -2i32..=2 {
            for dc in -2i32..=2 {
                let r = (center_row as i32 + dr) as usize;
                let c = (center_col as i32 + dc) as usize;
                // Signed, centered range (-2..=2): distance to the nearest
                // edge is 2 - |offset| (unlike the finder pattern's
                // 0-indexed 0..=6 range, where it's `min(d, 6-d)`).
                let dist = (2 - dr.abs()).min(2 - dc.abs());
                self.set_function(r, c, dist != 1);
            }
        }
    }

    fn draw_alignment_patterns(&mut self) {
        let positions = crate::tables::alignment_pattern_positions(self.version);
        if positions.is_empty() {
            return;
        }
        let first = positions[0];
        let last = positions[positions.len() - 1];
        for &r in &positions {
            for &c in &positions {
                // The 3 positions that would overlap a finder pattern:
                // top-left (first,first), top-right (first,last), bottom-left (last,first).
                let overlaps_finder =
                    (c == first || c == last) && r == first || (r == last && c == first);
                if overlaps_finder {
                    continue;
                }
                self.draw_alignment_pattern(r as usize, c as usize);
            }
        }
    }

    fn draw_timing_patterns(&mut self) {
        for p in 8..self.size - 8 {
            let dark = p % 2 == 0;
            self.set_function(6, p, dark);
            self.set_function(p, 6, dark);
        }
    }

    /// Mark (and zero-fill) the format-info and version-info areas as
    /// function modules, so data placement skips them. Call once, before
    /// data placement; the real bit values get overwritten later by
    /// `draw_format_info`/`draw_version_info` once the mask is chosen.
    pub fn reserve_format_and_version_areas(&mut self) {
        self.draw_format_info(0);
        if self.version.value() >= 7 {
            self.draw_version_info(0);
        }
    }

    /// Write the 15-bit format info word (both copies), per spec Figure 25.
    pub fn draw_format_info(&mut self, bits: u16) {
        let get = |i: u32| (bits >> i) & 1 != 0;
        let size = self.size;

        for i in 0..6 {
            self.set_function(8, i, get(i as u32));
        }
        self.set_function(8, 7, get(6));
        self.set_function(8, 8, get(7));
        self.set_function(7, 8, get(8));
        for i in 9..15u32 {
            self.set_function((14 - i) as usize, 8, get(i));
        }

        // 7 cells in column 8 (rows size-1..size-7), then 8 cells in row 8
        // (cols size-8..size-1) — the dark module at (size-8, 8) is the
        // corner cell deliberately left between these two strips.
        for i in 0..7u32 {
            self.set_function(size - 1 - i as usize, 8, get(i));
        }
        for i in 7..15u32 {
            self.set_function(8, size - 15 + i as usize, get(i));
        }
    }

    /// Write the 18-bit version info word (both copies, versions 7-40 only),
    /// per spec Figure 26.
    pub fn draw_version_info(&mut self, bits: u32) {
        let get = |i: u32| (bits >> i) & 1 != 0;
        let size = self.size;
        for i in 0..18u32 {
            let bit = get(i);
            let a = size - 11 + (i % 3) as usize;
            let b = (i / 3) as usize;
            self.set_function(a, b, bit);
            self.set_function(b, a, bit);
        }
    }

    /// The zigzag traversal order data/EC codeword bits are placed in (and
    /// read back from on decode): two-column strips scanned bottom-to-top
    /// then top-to-bottom alternately, right-to-left overall, skipping the
    /// vertical timing-pattern column and every function-pattern module.
    pub fn data_module_positions(&self) -> Vec<(usize, usize)> {
        let mut positions = Vec::with_capacity(self.size * self.size);
        let mut col = self.size as i32 - 1;
        let mut upward = true;
        while col > 0 {
            if col == 6 {
                col -= 1;
            }
            for step in 0..self.size {
                let row = if upward { self.size - 1 - step } else { step };
                for &c in &[col, col - 1] {
                    if c < 0 {
                        continue;
                    }
                    let c = c as usize;
                    if !self.is_function(row, c) {
                        positions.push((row, c));
                    }
                }
            }
            upward = !upward;
            col -= 2;
        }
        positions
    }

    /// Write `bits` into the data module positions in order. `bits.len()`
    /// must be exactly `data_module_positions().len()`.
    pub fn place_data_bits(&mut self, bits: &[bool]) {
        let positions = self.data_module_positions();
        debug_assert_eq!(positions.len(), bits.len());
        for (&(r, c), &bit) in positions.iter().zip(bits) {
            self.set(r, c, bit);
        }
    }

    /// Read back the data module bits in the same order they were placed.
    pub fn read_data_bits(&self) -> Vec<bool> {
        self.data_module_positions()
            .iter()
            .map(|&(r, c)| self.get(r, c))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_module_position_count_matches_raw_data_modules() {
        for v in 1..=40u8 {
            let version = Version::new(v).unwrap();
            let mut m = Matrix::new(version);
            m.draw_function_patterns();
            m.reserve_format_and_version_areas();
            let positions = m.data_module_positions();
            assert_eq!(
                positions.len(),
                crate::tables::num_raw_data_modules(version),
                "version {v}"
            );
        }
    }

    #[test]
    fn data_module_positions_are_unique_and_in_bounds() {
        let version = Version::new(7).unwrap();
        let mut m = Matrix::new(version);
        m.draw_function_patterns();
        m.reserve_format_and_version_areas();
        let positions = m.data_module_positions();
        let mut seen = std::collections::HashSet::new();
        for &(r, c) in &positions {
            assert!(r < m.size() && c < m.size());
            assert!(seen.insert((r, c)), "duplicate position {:?}", (r, c));
        }
    }

    #[test]
    fn place_then_read_round_trips() {
        let version = Version::new(3).unwrap();
        let mut m = Matrix::new(version);
        m.draw_function_patterns();
        m.reserve_format_and_version_areas();
        let n = m.data_module_positions().len();
        let bits: Vec<bool> = (0..n).map(|i| i % 3 == 0).collect();
        m.place_data_bits(&bits);
        assert_eq!(m.read_data_bits(), bits);
    }

    #[test]
    fn finder_pattern_center_is_dark() {
        let version = Version::new(1).unwrap();
        let mut m = Matrix::new(version);
        m.draw_function_patterns();
        assert!(m.get(0, 0)); // outer border (distance 0)
        assert!(m.get(3, 3)); // 3x3 core center (distance 3)
        assert!(m.get(2, 2)); // 3x3 core corner (distance 2)
        assert!(!m.get(1, 1)); // light ring (distance 1)
        assert!(!m.get(1, 3)); // light ring (distance 1)
    }
}
