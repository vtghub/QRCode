//! Closed-form projective transform mapping the unit square to an arbitrary
//! quadrilateral (the classic construction: e.g. Heckbert, *Fundamentals of
//! Texture Mapping and Image Warping*, 1989, App. A — exactly 4
//! correspondences fully determine a 2D homography, no least-squares needed).
//!
//! Used to map normalized module-grid coordinates to image pixel
//! coordinates for sampling, given the 4 detected reference points (3
//! finder-pattern centers + 1 alignment-pattern/estimated corner).

#[derive(Debug, Clone, Copy)]
pub struct PerspectiveTransform {
    a11: f64,
    a21: f64,
    a31: f64,
    a12: f64,
    a22: f64,
    a32: f64,
    a13: f64,
    a23: f64,
    a33: f64,
}

impl PerspectiveTransform {
    /// The transform mapping unit-square corners `(0,0), (1,0), (1,1), (0,1)`
    /// to `p0, p1, p2, p3` respectively (same cyclic order).
    pub fn from_unit_square_to_quad(
        p0: (f64, f64),
        p1: (f64, f64),
        p2: (f64, f64),
        p3: (f64, f64),
    ) -> Self {
        let (x0, y0) = p0;
        let (x1, y1) = p1;
        let (x2, y2) = p2;
        let (x3, y3) = p3;

        let dx1 = x1 - x2;
        let dx2 = x3 - x2;
        let dx3 = x0 - x1 + x2 - x3;
        let dy1 = y1 - y2;
        let dy2 = y3 - y2;
        let dy3 = y0 - y1 + y2 - y3;

        if dx3.abs() < 1e-9 && dy3.abs() < 1e-9 {
            // Degenerate case: p0..p3 already form a parallelogram, i.e. a
            // pure affine map (no perspective term needed).
            PerspectiveTransform {
                a11: x1 - x0,
                a21: x2 - x1,
                a31: x0,
                a12: y1 - y0,
                a22: y2 - y1,
                a32: y0,
                a13: 0.0,
                a23: 0.0,
                a33: 1.0,
            }
        } else {
            let denom = dx1 * dy2 - dx2 * dy1;
            let a13 = (dx3 * dy2 - dx2 * dy3) / denom;
            let a23 = (dx1 * dy3 - dx3 * dy1) / denom;
            PerspectiveTransform {
                a11: x1 - x0 + a13 * x1,
                a21: x3 - x0 + a23 * x3,
                a31: x0,
                a12: y1 - y0 + a13 * y1,
                a22: y3 - y0 + a23 * y3,
                a32: y0,
                a13,
                a23,
                a33: 1.0,
            }
        }
    }

    pub fn apply(&self, u: f64, v: f64) -> (f64, f64) {
        let denom = self.a13 * u + self.a23 * v + self.a33;
        let x = (self.a11 * u + self.a21 * v + self.a31) / denom;
        let y = (self.a12 * u + self.a22 * v + self.a32) / denom;
        (x, y)
    }

    /// General 3x3 matrix inverse (this transform is a homogeneous 3x3
    /// matrix `M` with `[x', y', w']^T = M [u, v, 1]^T`); used to build the
    /// image-to-unit-square direction from a unit-square-to-image transform.
    pub fn inverse(&self) -> Self {
        let m = [
            [self.a11, self.a21, self.a31],
            [self.a12, self.a22, self.a32],
            [self.a13, self.a23, self.a33],
        ];
        let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
        let inv_det = 1.0 / det;

        let c = |r0: usize, c0: usize, r1: usize, c1: usize| {
            m[r0][c0] * m[r1][c1] - m[r0][c1] * m[r1][c0]
        };

        PerspectiveTransform {
            a11: c(1, 1, 2, 2) * inv_det,
            a21: -c(0, 1, 2, 2) * inv_det,
            a31: c(0, 1, 1, 2) * inv_det,
            a12: -c(1, 0, 2, 2) * inv_det,
            a22: c(0, 0, 2, 2) * inv_det,
            a32: -c(0, 0, 1, 2) * inv_det,
            a13: c(1, 0, 2, 1) * inv_det,
            a23: -c(0, 0, 2, 1) * inv_det,
            a33: c(0, 0, 1, 1) * inv_det,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn axis_aligned_rectangle_is_a_pure_scale() {
        let t = PerspectiveTransform::from_unit_square_to_quad(
            (10.0, 20.0),
            (110.0, 20.0),
            (110.0, 120.0),
            (10.0, 120.0),
        );
        assert_eq!(t.apply(0.0, 0.0), (10.0, 20.0));
        assert_eq!(t.apply(1.0, 0.0), (110.0, 20.0));
        assert_eq!(t.apply(1.0, 1.0), (110.0, 120.0));
        assert_eq!(t.apply(0.0, 1.0), (10.0, 120.0));
        let (x, y) = t.apply(0.5, 0.5);
        assert!((x - 60.0).abs() < 1e-9 && (y - 70.0).abs() < 1e-9);
    }

    #[test]
    fn skewed_quad_maps_corners_exactly() {
        let corners = [(5.0, 5.0), (200.0, 15.0), (190.0, 210.0), (0.0, 190.0)];
        let t = PerspectiveTransform::from_unit_square_to_quad(
            corners[0], corners[1], corners[2], corners[3],
        );
        let unit_corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        for (uv, expected) in unit_corners.iter().zip(corners.iter()) {
            let (x, y) = t.apply(uv.0, uv.1);
            assert!(
                (x - expected.0).abs() < 1e-6,
                "x mismatch: {x} vs {}",
                expected.0
            );
            assert!(
                (y - expected.1).abs() < 1e-6,
                "y mismatch: {y} vs {}",
                expected.1
            );
        }
    }

    #[test]
    fn inverse_undoes_forward_transform() {
        let t = PerspectiveTransform::from_unit_square_to_quad(
            (12.0, 8.0),
            (203.0, 22.0),
            (188.0, 214.0),
            (3.0, 197.0),
        );
        let inv = t.inverse();
        for &(u, v) in &[(0.0, 0.0), (1.0, 0.0), (0.3, 0.7), (0.5, 0.5), (0.9, 0.1)] {
            let (x, y) = t.apply(u, v);
            let (u2, v2) = inv.apply(x, y);
            assert!((u - u2).abs() < 1e-6, "u mismatch: {u} vs {u2}");
            assert!((v - v2).abs() < 1e-6, "v mismatch: {v} vs {v2}");
        }
    }
}
