//! Refine the estimated position of a version's bottom-right-most alignment
//! pattern (a 5x5 concentric square) within a small search window around a
//! provisional estimate — used as the 4th correspondence point for
//! perspective correction on versions >= 2 (version 1 has no alignment
//! pattern; see `decode/mod.rs` for its parallelogram-law fallback).
//!
//! Detection looks for the *inner* 3 runs (light, dark-center, light)
//! rather than all 5 rings: the pattern's outer dark border sits directly
//! against ordinary (effectively random) data modules, which frequently
//! have the same color and merge into one run wider than a single module —
//! breaking any check that demands the border be an isolated, correctly-
//! sized run. The center square flanked by light on both sides has no such
//! problem and is a reliable, distinctive feature on its own.

use super::binarize::BinaryImage;

fn run_lengths_with_start(bits: &[bool]) -> Vec<(bool, u32, u32)> {
    let mut runs = Vec::new();
    if bits.is_empty() {
        return runs;
    }
    let mut cur = bits[0];
    let mut start = 0u32;
    let mut len = 0u32;
    for (i, &b) in bits.iter().enumerate() {
        if b == cur {
            len += 1;
        } else {
            runs.push((cur, start, len));
            cur = b;
            start = i as u32;
            len = 1;
        }
    }
    runs.push((cur, start, len));
    runs
}

/// Checked tightly against the known `module_size` (not a self-derived
/// average): surrounding data modules are essentially random, and some
/// short run of them will often satisfy a loose self-consistency check by
/// pure chance, producing a confident-looking false match.
fn matches_module_size(len: f64, expected_unit: f64) -> bool {
    let tol = expected_unit * 0.4 + 1.0;
    (len - expected_unit).abs() <= tol
}

/// Find the best light-dark-light run triple (by proximity to
/// `expected_pos`) in a 1D scan, returning the dark run's center position.
fn best_center_match(
    bits: &[bool],
    offset: f64,
    expected_pos: f64,
    module_size: f64,
) -> Option<(f64, f64)> {
    let runs = run_lengths_with_start(bits);
    let mut best: Option<(f64, f64)> = None; // (center, dist)
    for w in runs.windows(3) {
        if w[0].0 || !w[1].0 || w[2].0 {
            continue; // need light, dark, light
        }
        let lens = [w[0].2 as f64, w[1].2 as f64, w[2].2 as f64];
        if !lens.iter().all(|&l| matches_module_size(l, module_size)) {
            continue;
        }
        let center = offset + w[1].1 as f64 + w[1].2 as f64 / 2.0;
        let dist = (center - expected_pos).abs();
        if best.is_none_or(|(_, best_dist)| dist < best_dist) {
            best = Some((center, dist));
        }
    }
    best
}

/// Search a window of radius `~3 * module_size` around `(expected_x,
/// expected_y)` for the alignment pattern's center square, returning its
/// refined center if found (returns `None` rather than guessing when no
/// confident match exists — the caller decides the fallback).
pub fn locate_alignment_pattern(
    img: &BinaryImage,
    expected_x: f64,
    expected_y: f64,
    module_size: f64,
) -> Option<(f64, f64)> {
    let radius = ((module_size * 3.0).max(4.0)) as i64;
    let cx = expected_x.round() as i64;
    let cy = expected_y.round() as i64;
    let x_lo = (cx - radius - 2).max(0);
    let x_hi = (cx + radius + 2).min(img.width as i64 - 1);
    if x_hi <= x_lo {
        return None;
    }

    let mut best_row: Option<(f64, f64, f64)> = None; // (x, y, dist)
    for y in (cy - radius).max(0)..=(cy + radius).min(img.height as i64 - 1) {
        let bits: Vec<bool> = (x_lo..=x_hi)
            .map(|x| img.get(x as usize, y as usize))
            .collect();
        if let Some((x, dist)) = best_center_match(&bits, x_lo as f64, expected_x, module_size) {
            let total_dist = (dist * dist + (y as f64 - expected_y).powi(2)).sqrt();
            if best_row.is_none_or(|(_, _, best_dist)| total_dist < best_dist) {
                best_row = Some((x, y as f64, total_dist));
            }
        }
    }
    let (x, _, _) = best_row?;

    // Refine y with a vertical scan at the found column.
    let y_lo = (cy - radius - 2).max(0);
    let y_hi = (cy + radius + 2).min(img.height as i64 - 1);
    if y_hi <= y_lo {
        return best_row.map(|(x, y, _)| (x, y));
    }
    let col_x = x.round() as usize;
    let bits: Vec<bool> = (y_lo..=y_hi).map(|y| img.get(col_x, y as usize)).collect();
    let best_y = best_center_match(&bits, y_lo as f64, expected_y, module_size);

    match best_y {
        Some((y, _)) => Some((x, y)),
        None => best_row.map(|(x, y, _)| (x, y)),
    }
}
