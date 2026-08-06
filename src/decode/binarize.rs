//! Grayscale conversion + Otsu global thresholding, turning a photo into a
//! `true`-means-dark bit grid at pixel resolution.
//!
//! Global Otsu handles uniform lighting well (and is what this crate's own
//! synthetic test images use); a scanned symbol under a strong lighting
//! gradient is a known limitation a local/adaptive threshold would improve
//! on — documented here rather than silently assumed away.

use image::{DynamicImage, GrayImage};

pub struct BinaryImage {
    pub width: usize,
    pub height: usize,
    /// `true` = dark, row-major.
    pub dark: Vec<bool>,
}

impl BinaryImage {
    pub fn get(&self, x: usize, y: usize) -> bool {
        self.dark[y * self.width + x]
    }
}

fn otsu_threshold(gray: &GrayImage) -> u8 {
    let mut hist = [0u32; 256];
    for p in gray.pixels() {
        hist[p.0[0] as usize] += 1;
    }
    let total: u32 = hist.iter().sum();
    if total == 0 {
        return 128;
    }

    let sum_all: f64 = hist
        .iter()
        .enumerate()
        .map(|(i, &h)| i as f64 * h as f64)
        .sum();

    let mut sum_bg = 0f64;
    let mut weight_bg = 0u32;
    let mut best_variance = -1f64;
    // The means at the best split, not the raw threshold index `t` itself:
    // when the histogram has a gap (the common case for a clean black/white
    // scan), every `t` inside that gap ties for maximum variance, and a
    // naive "first `t` to hit the max" pick lands right at the edge of the
    // dark cluster — e.g. threshold 20 instead of ~125 for peaks at 20 and
    // 230. That misclassifies real, slightly-off-black anti-aliased pixels
    // as light. Returning the midpoint of the two class means at the
    // winning split places the cutoff in the middle of the gap instead.
    let mut best_means: (f64, f64) = (0.0, 255.0);

    for (t, &h) in hist.iter().enumerate() {
        weight_bg += h;
        if weight_bg == 0 {
            continue;
        }
        let weight_fg = total - weight_bg;
        if weight_fg == 0 {
            break;
        }
        sum_bg += t as f64 * h as f64;
        let mean_bg = sum_bg / weight_bg as f64;
        let mean_fg = (sum_all - sum_bg) / weight_fg as f64;
        let variance = weight_bg as f64 * weight_fg as f64 * (mean_bg - mean_fg).powi(2);
        if variance > best_variance {
            best_variance = variance;
            best_means = (mean_bg, mean_fg);
        }
    }
    (((best_means.0 + best_means.1) / 2.0).round() as i32).clamp(0, 255) as u8
}

pub fn binarize(image: &DynamicImage) -> BinaryImage {
    let gray = image.to_luma8();
    let threshold = otsu_threshold(&gray);
    let (width, height) = (gray.width() as usize, gray.height() as usize);
    let dark = gray.pixels().map(|p| p.0[0] <= threshold).collect();
    BinaryImage {
        width,
        height,
        dark,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Luma, RgbImage};

    #[test]
    fn separates_black_and_white_halves() {
        let mut img = RgbImage::new(20, 10);
        for (x, y, p) in img.enumerate_pixels_mut() {
            *p = if x < 10 {
                image::Rgb([0, 0, 0])
            } else {
                image::Rgb([255, 255, 255])
            };
            let _ = y;
        }
        let bin = binarize(&DynamicImage::ImageRgb8(img));
        assert!(bin.get(2, 5));
        assert!(!bin.get(15, 5));
    }

    #[test]
    fn otsu_threshold_splits_bimodal_histogram() {
        let mut gray = GrayImage::new(10, 10);
        for (i, p) in gray.pixels_mut().enumerate() {
            *p = Luma([if i % 2 == 0 { 20 } else { 230 }]);
        }
        let t = otsu_threshold(&gray);
        assert!(t > 20 && t < 230);
    }
}
