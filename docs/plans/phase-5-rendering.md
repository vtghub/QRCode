# Phase 5: Rendering (SVG + PNG)

## Context

`QrCode::to_matrix()` (Phase 4) is the zero-dependency baseline, but real usage needs actual image output. This phase adds two renderers on top of it without touching any encode logic.

## Approach

- `render/svg.rs`: pure string building, no dependency — one `<path>` element covering every dark module, with a configurable module size and quiet zone (the spec recommends >= 4 modules of quiet zone for reliable scanning).
- `render/raster.rs` (behind the default-on `image-io` feature): renders to a `GrayImage` via the `image` crate and can save directly to PNG. This is the crate's only external dependency, and it's optional — `render::svg` and `QrCode::to_matrix()` both work with `--no-default-features`.
- `render/mod.rs`: re-exports both, with `raster` gated behind `#[cfg(feature = "image-io")]`.

## Files touched

- `src/render/mod.rs`, `src/render/svg.rs`, `src/render/raster.rs`
- `src/lib.rs` (adds `pub mod render;`)

## Verification

- `cargo test`: 44 tests pass (default features); `cargo test --no-default-features`: 42 tests pass (the 2 raster-specific tests are compiled out, confirming the feature gate actually works, not just declared).
- `render::svg::to_svg` test asserts the SVG's path-command count matches the matrix's actual dark-module count (every dark module renders, nothing dropped/duplicated).
- `render::raster::to_image` tests assert output dimensions match `(size + 2*quiet_zone) * module_size` and that the quiet zone is entirely light.
