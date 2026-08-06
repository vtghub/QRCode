# Phase 7: Image decode

## Context

The final headline "deficiency fix": decoding a real photo (rotation, perspective skew, noise), not just reading back the encoder's own clean output. This is the hardest phase — it needs binarization, finder-pattern detection, a real projective transform, and alignment-pattern refinement, all composed and then handed off to Phase 6's already-proven `decode_matrix`.

## Approach

- `decode/binarize.rs`: grayscale + global Otsu thresholding to a pixel-resolution bit grid. Global Otsu is fine under uniform lighting (including this crate's own synthetic test images); documented as a known limitation for strongly uneven real-world lighting, where a local/adaptive threshold would do better.
- `decode/finder.rs`: the spec's own 1:1:3:1:1 module-ratio run-length scan, cross-verified vertically, clustered, then ordered into top-left/top-right/bottom-left via the diagonal-distance + cross-product-sign method (verified against a known unrotated layout, and against every permutation of input order, in this module's tests).
- `decode/perspective.rs`: closed-form unit-square-to-quadrilateral projective transform (Heckbert-style — exactly 4 correspondences fully determine a 2D homography, no least-squares needed) plus general 3x3 matrix inversion, used both to map grid coordinates to image pixels and (in this module's own tests) to synthesize rotated/skewed test images via inverse sampling.
- `decode/alignment.rs`: refines the alignment pattern's position within a small search window around a provisional estimate — matching only the *inner* 3 runs (light, dark-center, light) rather than all 5 rings, because the outer dark border sits directly against ordinary (effectively random) data modules and frequently merges into one oversized run.
- `decode/mod.rs`: `decode_image`/`decode_file`/`decode_bytes` — binarize, locate finder patterns, estimate version from finder-pattern geometry, build the perspective transform (using the refined alignment pattern as the 4th correspondence point on versions >= 2, a parallelogram-law estimate on version 1), sample the module grid, cross-check version info for versions >= 7, then defer to `decode_matrix`.

## Files touched

- `src/decode/binarize.rs`, `src/decode/finder.rs`, `src/decode/perspective.rs`, `src/decode/alignment.rs` (new)
- `src/decode/mod.rs`, `src/decode/format_version.rs` (extended: `decode_image`/`decode_file`/`decode_bytes`, `read_version_info`)

## Verification

- `cargo test`: 60 tests pass (default), 47 (`--no-default-features` — all image-decode tests correctly compiled out). `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` both clean, both configs.
- `decodes_an_untransformed_rendered_image`, `decodes_a_rotated_image` (17-degree rotation), `decodes_an_image_under_mild_perspective_skew` (trapezoid distortion), `decodes_higher_version_with_alignment_pattern_after_rotation` (version >= 5, exercising the alignment-pattern search path) — all recover the exact original data from synthetically distorted renders of the encoder's own output.

## Real bugs found and fixed here

1. **`build_transform`'s final composition** divided already-correct image-space corner pixel coordinates by `size` a second time before using them as homography targets — a leftover from an earlier, incorrect derivation. Caught immediately: `decodes_an_untransformed_rendered_image` failed with `FormatInfoUnrecoverable` (garbage sample positions), not a subtle wrong-answer.
2. **Alignment-pattern search tolerance was self-relative** (derived from the candidate window's own average run length) rather than anchored to the already-known `module_size` — far too permissive, since surrounding data modules are effectively random and some short run of them would satisfy a loose self-consistency check by chance. Tightened to compare against the known module size directly.
3. **Alignment-pattern search required all 5 rings to be isolated runs** — but the outer dark border sits directly against data modules and frequently merges into one oversized run. Redesigned to match only the inner 3 runs (light, dark-center, light), which has no such problem.
4. **Otsu threshold tie-breaking**: when the histogram has a gap (the common case for a clean black/white scan), every threshold `t` inside that gap ties for maximum between-class variance, and picking the first tied `t` lands right at the edge of the dark cluster (e.g. threshold 20 for peaks at 20 and 230) instead of the middle of the gap (~125) — misclassifying real, slightly-off-black anti-aliased pixels as light. Fixed to return the midpoint of the two class means at the winning split.
5. **The `draw_alignment_pattern` distance-formula bug from Phase 4** was finally caught here, once the alignment-pattern *search* needed the real concentric-ring shape to find anything in a rendered image (see Phase 4's plan doc and `docs/MEMORY.md` for the fix and the reasoning on why round-trip tests couldn't catch it).
