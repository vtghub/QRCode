//! Locate the 3 finder patterns in a binarized image via the classic
//! 1:1:3:1:1 module-ratio run-length scan (spec §6.3.3's own description of
//! the finder pattern's defining proportions), cross-verified vertically,
//! clustered, then ordered into top-left/top-right/bottom-left — robust to
//! the symbol appearing at an arbitrary position/rotation in frame (within
//! this module's documented tolerance for skew/noise).

use super::binarize::BinaryImage;
use crate::error::QrError;

#[derive(Debug, Clone, Copy)]
pub struct FinderPattern {
    pub x: f64,
    pub y: f64,
    pub module_size: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct FinderTriple {
    pub top_left: FinderPattern,
    pub top_right: FinderPattern,
    pub bottom_left: FinderPattern,
}

/// `(color, start, length)` triples for a row/column of bits.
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

/// If 5 consecutive run lengths match the 1:1:3:1:1 ratio (within
/// tolerance), return the estimated module size.
fn check_finder_ratio(lens: [f64; 5]) -> Option<f64> {
    let total = lens.iter().sum::<f64>();
    let unit = total / 7.0;
    if unit < 0.6 {
        return None;
    }
    let tol = unit * 0.6 + 1.5;
    let expected = [unit, unit, unit * 3.0, unit, unit];
    for i in 0..5 {
        if (lens[i] - expected[i]).abs() > tol {
            return None;
        }
    }
    Some(unit)
}

struct Candidate {
    x: f64,
    y: f64,
    module_size: f64,
}

fn scan_row_for_candidates(img: &BinaryImage, y: usize, out: &mut Vec<Candidate>) {
    let bits: Vec<bool> = (0..img.width).map(|x| img.get(x, y)).collect();
    let runs = run_lengths_with_start(&bits);
    if runs.len() < 5 {
        return;
    }
    for w in runs.windows(5) {
        if !w[0].0 {
            continue; // must start on a dark run
        }
        let lens = [
            w[0].2 as f64,
            w[1].2 as f64,
            w[2].2 as f64,
            w[3].2 as f64,
            w[4].2 as f64,
        ];
        let Some(unit) = check_finder_ratio(lens) else {
            continue;
        };
        let center_x = w[2].1 as f64 + w[2].2 as f64 / 2.0;

        // Vertical cross-check at this x through the row y: the column
        // should show a similar 1:1:3:1:1 pattern centered near y.
        let col_bits: Vec<bool> = (0..img.height)
            .map(|yy| img.get(center_x as usize, yy))
            .collect();
        let col_runs = run_lengths_with_start(&col_bits);
        let Some(run_idx) = col_runs.iter().position(|&(color, start, len)| {
            color && (start as usize) <= y && y < (start + len) as usize
        }) else {
            continue;
        };
        if run_idx < 2 || run_idx + 2 >= col_runs.len() {
            continue;
        }
        let vlens = [
            col_runs[run_idx - 2].2 as f64,
            col_runs[run_idx - 1].2 as f64,
            col_runs[run_idx].2 as f64,
            col_runs[run_idx + 1].2 as f64,
            col_runs[run_idx + 2].2 as f64,
        ];
        let Some(vunit) = check_finder_ratio(vlens) else {
            continue;
        };
        let center_y = col_runs[run_idx].1 as f64 + col_runs[run_idx].2 as f64 / 2.0;

        out.push(Candidate {
            x: center_x,
            y: center_y,
            module_size: (unit + vunit) / 2.0,
        });
    }
}

fn cluster_candidates(candidates: Vec<Candidate>) -> Vec<FinderPattern> {
    struct Cluster {
        sum_x: f64,
        sum_y: f64,
        sum_size: f64,
        count: u32,
    }
    let mut clusters: Vec<Cluster> = Vec::new();
    for c in candidates {
        let mut merged = false;
        for cl in clusters.iter_mut() {
            let cx = cl.sum_x / cl.count as f64;
            let cy = cl.sum_y / cl.count as f64;
            let avg_size = cl.sum_size / cl.count as f64;
            let dist = ((c.x - cx).powi(2) + (c.y - cy).powi(2)).sqrt();
            if dist < avg_size * 2.0 {
                cl.sum_x += c.x;
                cl.sum_y += c.y;
                cl.sum_size += c.module_size;
                cl.count += 1;
                merged = true;
                break;
            }
        }
        if !merged {
            clusters.push(Cluster {
                sum_x: c.x,
                sum_y: c.y,
                sum_size: c.module_size,
                count: 1,
            });
        }
    }
    clusters.sort_by_key(|c| std::cmp::Reverse(c.count));
    clusters
        .into_iter()
        .map(|c| FinderPattern {
            x: c.sum_x / c.count as f64,
            y: c.sum_y / c.count as f64,
            module_size: c.sum_size / c.count as f64,
        })
        .collect()
}

/// Order 3 finder-pattern centers into (top-left, top-right, bottom-left).
/// The diagonal pair (top-right, bottom-left) is the two points farthest
/// apart; the remaining point is top-left. Which of the diagonal pair is
/// top-right vs. bottom-left is resolved by the sign of the cross product
/// `(a - tl) x (b - tl)` in image coordinates (x = column, y = row,
/// increasing right/down) — verified against a known unrotated layout in
/// this module's tests.
fn order_finder_patterns(points: [FinderPattern; 3]) -> FinderTriple {
    let dist2 = |a: &FinderPattern, b: &FinderPattern| {
        let dx = a.x - b.x;
        let dy = a.y - b.y;
        dx * dx + dy * dy
    };
    let d01 = dist2(&points[0], &points[1]);
    let d02 = dist2(&points[0], &points[2]);
    let d12 = dist2(&points[1], &points[2]);

    let (top_left, a, b) = if d01 >= d02 && d01 >= d12 {
        (points[2], points[0], points[1])
    } else if d02 >= d01 && d02 >= d12 {
        (points[1], points[0], points[2])
    } else {
        (points[0], points[1], points[2])
    };

    let v1 = (a.x - top_left.x, a.y - top_left.y);
    let v2 = (b.x - top_left.x, b.y - top_left.y);
    let cross = v1.0 * v2.1 - v1.1 * v2.0;

    let (top_right, bottom_left) = if cross > 0.0 { (a, b) } else { (b, a) };
    FinderTriple {
        top_left,
        top_right,
        bottom_left,
    }
}

/// Find and order the 3 finder patterns in `img`. Scans every row (cheap
/// relative to typical photo sizes; a production system might subsample)
/// and cross-verifies each hit vertically before clustering.
pub fn locate_finder_patterns(img: &BinaryImage) -> Result<FinderTriple, QrError> {
    let mut candidates = Vec::new();
    for y in 0..img.height {
        scan_row_for_candidates(img, y, &mut candidates);
    }
    let clusters = cluster_candidates(candidates);
    if clusters.len() < 3 {
        return Err(QrError::FinderPatternNotFound);
    }
    let top3 = [clusters[0], clusters[1], clusters[2]];
    Ok(order_finder_patterns(top3))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_an_unrotated_layout_correctly() {
        // Image coordinates: x = column (right+), y = row (down+).
        let points = [
            FinderPattern {
                x: 300.0,
                y: 20.0,
                module_size: 4.0,
            }, // top-right
            FinderPattern {
                x: 20.0,
                y: 20.0,
                module_size: 4.0,
            }, // top-left
            FinderPattern {
                x: 20.0,
                y: 300.0,
                module_size: 4.0,
            }, // bottom-left
        ];
        let triple = order_finder_patterns(points);
        assert!((triple.top_left.x - 20.0).abs() < 1e-9 && (triple.top_left.y - 20.0).abs() < 1e-9);
        assert!(
            (triple.top_right.x - 300.0).abs() < 1e-9 && (triple.top_right.y - 20.0).abs() < 1e-9
        );
        assert!(
            (triple.bottom_left.x - 20.0).abs() < 1e-9
                && (triple.bottom_left.y - 300.0).abs() < 1e-9
        );
    }

    #[test]
    fn orders_correctly_regardless_of_input_permutation() {
        let tl = FinderPattern {
            x: 50.0,
            y: 60.0,
            module_size: 3.0,
        };
        let tr = FinderPattern {
            x: 250.0,
            y: 55.0,
            module_size: 3.0,
        };
        let bl = FinderPattern {
            x: 45.0,
            y: 260.0,
            module_size: 3.0,
        };
        for perm in [[tl, tr, bl], [tr, bl, tl], [bl, tl, tr], [tl, bl, tr]] {
            let triple = order_finder_patterns(perm);
            assert!((triple.top_left.x - tl.x).abs() < 1e-9);
            assert!((triple.top_right.x - tr.x).abs() < 1e-9);
            assert!((triple.bottom_left.x - bl.x).abs() < 1e-9);
        }
    }
}
