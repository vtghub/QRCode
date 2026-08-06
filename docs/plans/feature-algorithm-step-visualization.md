# Feature: Step-by-step "how this was encoded/decoded" trace in the web UI

## Context

The web UI showed only final results (rendered QR / decoded text plus version-level-mask metadata) — no insight into *how* the crate got there. The user asked for an "intuitive" step-by-step breakdown, and confirmed via clarifying questions: go deep (surface genuinely new internals — per-mask penalty scores, per-segment bit costs, per-block EC error counts, finder-pattern coordinates — that the crate already computes but discards), presented as a static expandable list (no animated step-through).

## Approach

**`qrcode` crate**: additive public API exposing internals that were already computed and thrown away.
- `mask::choose_and_apply_best_mask` now returns `(u8, [u32; 8])` — all 8 masks' penalty scores, not just the winner (it already looped all 8; only the "keep the rest" part was new).
- `reed_solomon::correct` now returns `Result<usize, QrError>` — byte errors actually corrected, not just success/failure.
- New `SegmentInfo { mode, start, end, bit_cost }` (re-exported at crate root), shared by both directions: `encoder::Encoded.segments` (populated from the DP's chosen segments + the un-test-gated `segment::segment_data_bits` formula) and a new `decode::segments::parse_segments_verbose` (tracks each segment via a new `BitReader::bit_position()`).
- `QrCode` gained `segments()`, `mask_scores()`, plus cheap on-demand getters (`capacity_bits()`, `num_ec_blocks()`, `ec_codewords_per_block()`, `data_codewords_per_block()`) derived from already-existing `tables.rs`/`encoder::block_data_lengths` calls.
- `decode::format_version::read_format_info` now also reports which of the 2 redundant copies matched.
- New `decode::{EcBlockReport, DecodeTrace, ImageDecodeTrace}` plus `decode_matrix_verbose`/`decode_image_verbose`: both `decode_matrix`/`decode_image` were refactored into thin wrappers around new `*_internal` functions that always compute the trace, so there's exactly one code path per decode direction (no drift risk between a "fast" and "verbose" variant). `ImageDecodeTrace` (binarized image dimensions/bitmap, 3 finder-pattern `(x, y, module_size)` triples, estimated version) is plain data with no `image`-crate dependency, so it needs no feature gating itself — only `decode_image`/`decode_image_verbose` (which populate it) stay behind `image-io`.

**`qrcode-wasm`**: no new dependencies — `wasm-bindgen` natively supports `Vec<T>` return values for `#[wasm_bindgen]`-annotated `T`, so no `serde`/JSON round-trip was needed. New small JS-facing structs (`SegmentInfoJs`, `EcBlockInfoJs`, `FinderPatternJs`); `EncodeResult`/`DecodeResult` extended with the full trace (`decode_rgba` switched from `decode_image` to `decode_image_verbose` — the image trace is always present since `decode_rgba` always goes through the image path).

**`web/`**: a new `<details open>` "How this was encoded/decoded" block under each tab's result (native, no custom accordion JS). Encode: segment list (mode badge + text + bit cost), a capacity-used bar, EC block layout, all 8 mask scores as CSS bar rows with the winner highlighted. Decode: a canvas redrawing the binarized image with 3 colored/labeled boxes over the located finder patterns, which format-info copy was used, an EC-block table (errors-corrected rows highlighted), and the same segment-list rendering. `start`/`end` on a segment are UTF-8 *byte* offsets (matching Rust's `&[u8]`) — `app.js`'s `segmentText()` helper re-encodes the JS string to bytes before slicing, so multi-byte characters don't misalign the boundaries.

## Files touched

- `src/segment.rs` (`SegmentInfo`, un-gated `segment_data_bits`), `src/bitstream.rs` (`BitReader::bit_position`), `src/encoder.rs` (`Encoded.segments`), `src/mask.rs`, `src/reed_solomon.rs`, `src/decode/format_version.rs`, `src/decode/segments.rs` (`parse_segments_verbose`), `src/decode/mod.rs` (the bulk of the new types/functions), `src/qrcode.rs` (new getters), `src/lib.rs` (re-exports)
- `web/wasm-bindings/src/lib.rs` (rewritten to thread the trace through)
- `web/index.html`, `web/style.css`, `web/app.js`, `web/tests/smoke.mjs` (2 new assertions)

## Verification

- `cargo test`/`--no-default-features`: 63/49 passing (+3/+2 new tests) — a mask-score cross-check (`mask.rs`), an encode/decode segment round-trip agreement check (`decode/mod.rs`), an EC-error-count assertion on the existing corrupted-codeword test, and an `ImageDecodeTrace` sanity check (`decode/mod.rs`'s `image_tests`).
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` (both feature configs), `cargo clippy -p qrcode-wasm --target wasm32-unknown-unknown --all-targets -- -D warnings` — all clean.
- `web/build.sh` + Playwright smoke test (`npm test`, 7 checks now, up from 5) — real in-browser round trip confirming both trace panels render (segments, 8 mask-score bars, finder-pattern canvas, EC-block table), zero console errors.
- Manually driven with a headless Chromium session and screenshotted in both light and dark color schemes to confirm the new panels read correctly against the existing theme-aware CSS.
