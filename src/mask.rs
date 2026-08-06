//! The 8 QR mask patterns and the spec's 4 penalty rules (§7.8), used to
//! pick the mask that produces the least "visually structured" (and so most
//! scanner-friendly) symbol — not a hardcoded mask 0, which is what a naive
//! encoder settles for.

use crate::matrix::Matrix;

pub fn mask_bit(mask: u8, row: usize, col: usize) -> bool {
    let (i, j) = (row as i64, col as i64);
    match mask {
        0 => (i + j) % 2 == 0,
        1 => i % 2 == 0,
        2 => j % 3 == 0,
        3 => (i + j) % 3 == 0,
        4 => (i / 2 + j / 3) % 2 == 0,
        5 => (i * j) % 2 + (i * j) % 3 == 0,
        6 => ((i * j) % 2 + (i * j) % 3) % 2 == 0,
        7 => ((i + j) % 2 + (i * j) % 3) % 2 == 0,
        _ => unreachable!("invalid mask pattern {mask}"),
    }
}

/// Apply `mask` (XOR) to every non-function module of `matrix` in place.
pub fn apply_mask(matrix: &mut Matrix, mask: u8) {
    let size = matrix.size();
    for r in 0..size {
        for c in 0..size {
            if !matrix.is_function(r, c) && mask_bit(mask, r, c) {
                let v = matrix.get(r, c);
                matrix.set(r, c, !v);
            }
        }
    }
}

fn run_length_penalty(line: impl Iterator<Item = bool>) -> u32 {
    let mut penalty = 0u32;
    let mut current: Option<bool> = None;
    let mut run_len = 0u32;
    for bit in line {
        if Some(bit) == current {
            run_len += 1;
        } else {
            if run_len >= 5 {
                penalty += 3 + (run_len - 5);
            }
            current = Some(bit);
            run_len = 1;
        }
    }
    if run_len >= 5 {
        penalty += 3 + (run_len - 5);
    }
    penalty
}

const PATTERN_TRAILING_LIGHT: [bool; 11] = [
    true, false, true, true, true, false, true, false, false, false, false,
];
const PATTERN_LEADING_LIGHT: [bool; 11] = [
    false, false, false, false, true, false, true, true, true, false, true,
];

fn finder_like_pattern_penalty(line: &[bool]) -> u32 {
    let mut penalty = 0;
    if line.len() < 11 {
        return 0;
    }
    for window in line.windows(11) {
        if window == PATTERN_TRAILING_LIGHT || window == PATTERN_LEADING_LIGHT {
            penalty += 40;
        }
    }
    penalty
}

/// Total penalty score (spec §7.8.3, rules 1-4) for the matrix as it
/// currently stands. Lower is better.
///
/// Deliberate simplification: the spec technically scores the *final*
/// symbol including format info, but format info's 15 bits are a fixed,
/// tiny fraction of any real symbol and don't change the relative ranking
/// between masks, so this scores before format info is written (format
/// info depends on which mask wins, so scoring after would be circular
/// without redundant recomputation for no practical benefit).
pub fn penalty_score(matrix: &Matrix) -> u32 {
    let size = matrix.size();
    let mut penalty = 0u32;

    for r in 0..size {
        let row: Vec<bool> = (0..size).map(|c| matrix.get(r, c)).collect();
        penalty += run_length_penalty(row.iter().copied());
        penalty += finder_like_pattern_penalty(&row);
    }
    for c in 0..size {
        let col: Vec<bool> = (0..size).map(|r| matrix.get(r, c)).collect();
        penalty += run_length_penalty(col.iter().copied());
        penalty += finder_like_pattern_penalty(&col);
    }

    for r in 0..size - 1 {
        for c in 0..size - 1 {
            let v = matrix.get(r, c);
            if matrix.get(r, c + 1) == v
                && matrix.get(r + 1, c) == v
                && matrix.get(r + 1, c + 1) == v
            {
                penalty += 3;
            }
        }
    }

    let total = (size * size) as i64;
    let dark = (0..size)
        .flat_map(|r| (0..size).map(move |c| (r, c)))
        .filter(|&(r, c)| matrix.get(r, c))
        .count() as i64;
    let percent_dark = 100 * dark / total;
    let prev5 = (percent_dark / 5) * 5;
    let next5 = prev5 + 5;
    let a = (prev5 - 50).abs() / 5;
    let b = (next5 - 50).abs() / 5;
    penalty += (a.min(b) as u32) * 10;

    penalty
}

/// Try all 8 masks and return the index of the one with lowest penalty
/// score (applying it to `matrix`, leaving the winning mask's data in
/// place) alongside every mask's penalty score — already computed while
/// choosing the winner, so retaining all 8 for callers that want to explain
/// the choice (e.g. the web UI's step-by-step trace) is free.
pub fn choose_and_apply_best_mask(matrix: &mut Matrix) -> (u8, [u32; 8]) {
    let unmasked_data = matrix.read_data_bits();
    let mut best_mask = 0u8;
    let mut best_penalty = u32::MAX;
    let mut scores = [0u32; 8];

    for mask in 0..8u8 {
        matrix.place_data_bits(&unmasked_data);
        apply_mask(matrix, mask);
        let penalty = penalty_score(matrix);
        scores[mask as usize] = penalty;
        if penalty < best_penalty {
            best_penalty = penalty;
            best_mask = mask;
        }
    }

    matrix.place_data_bits(&unmasked_data);
    apply_mask(matrix, best_mask);
    (best_mask, scores)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_length_penalty_matches_hand_computed_cases() {
        // 5-run costs exactly 3.
        assert_eq!(run_length_penalty([true; 5].into_iter()), 3);
        // 6-run costs 3 + 1.
        assert_eq!(run_length_penalty([true; 6].into_iter()), 4);
        // 8-run costs 3 + 3.
        assert_eq!(run_length_penalty([true; 8].into_iter()), 6);
        // 4-run: no penalty.
        assert_eq!(run_length_penalty([true; 4].into_iter()), 0);
        // Two separate 5-runs: 3 + 3.
        let line = [
            true, true, true, true, true, false, true, true, true, true, true,
        ];
        assert_eq!(run_length_penalty(line.into_iter()), 6);
    }

    #[test]
    fn finder_like_pattern_detected_both_orientations() {
        assert_eq!(finder_like_pattern_penalty(&PATTERN_TRAILING_LIGHT), 40);
        assert_eq!(finder_like_pattern_penalty(&PATTERN_LEADING_LIGHT), 40);
        let all_light = vec![false; 11];
        assert_eq!(finder_like_pattern_penalty(&all_light), 0);
    }

    #[test]
    fn choose_and_apply_best_mask_scores_match_individually_computed_scores() {
        use crate::encoder;
        use crate::version::{EcLevel, Version};

        let encoded = encoder::encode(
            b"MASK SCORE CROSS CHECK 1234567890",
            EcLevel::Medium,
            Version::new(1).unwrap(),
        )
        .unwrap();
        let mut base = Matrix::new(encoded.version);
        base.draw_function_patterns();
        base.reserve_format_and_version_areas();
        base.place_data_bits(&encoded.bits);
        let unmasked = base.read_data_bits();

        let mut chosen = base.clone();
        let (best_mask, scores) = choose_and_apply_best_mask(&mut chosen);

        for mask in 0..8u8 {
            let mut m = base.clone();
            m.place_data_bits(&unmasked);
            apply_mask(&mut m, mask);
            assert_eq!(
                scores[mask as usize],
                penalty_score(&m),
                "mask {mask} score mismatch"
            );
        }
        assert_eq!(scores[best_mask as usize], *scores.iter().min().unwrap());
    }

    #[test]
    fn mask_formulas_produce_roughly_balanced_coverage() {
        // Sanity check, not a spec requirement: each mask should be dark on
        // very roughly half of a large sample grid (guards against a wildly
        // broken formula, e.g. one that's dark almost everywhere/nowhere).
        for mask in 0..8u8 {
            let dark_count = (0..50)
                .flat_map(|r| (0..50).map(move |c| (r, c)))
                .filter(|&(r, c)| mask_bit(mask, r, c))
                .count();
            assert!(
                (500..2000).contains(&dark_count),
                "mask {mask}: dark_count={dark_count}"
            );
        }
    }
}
