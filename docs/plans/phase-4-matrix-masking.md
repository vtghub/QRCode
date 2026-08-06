# Phase 4: Matrix construction + masking

## Context

This is where the crate becomes usable: the module grid (finder/timing/alignment patterns, format/version info reservation, data placement) and mask selection come together into a real, spec-shaped QR symbol behind a public `QrCode` type.

## Approach

- `matrix.rs`: function-pattern placement (finder patterns with their concentric-ring rule, separators, timing patterns, alignment patterns, dark module, format/version info reservation) and, critically, `data_module_positions` — the single shared zigzag traversal both the encoder's writer (`place_data_bits`) and (from Phase 6 on) the decoder's reader (`read_data_bits`) use, so the two directions can't silently disagree on ordering.
- `mask.rs`: all 8 mask formulas plus the spec's 4 penalty rules (run-length, 2x2 blocks, finder-like patterns, dark-module balance), and `choose_and_apply_best_mask`, which evaluates all 8 rather than hardcoding one — the plan's second headline "deficiency fix."
- `qrcode.rs`: public `QrCode::encode()`/`encode_with_min_version()`, tying `encoder.rs` + `matrix.rs` + `mask.rs` together into a finished symbol, plus `to_matrix()`.

## Files touched

- `src/matrix.rs`, `src/mask.rs`, `src/qrcode.rs`
- `src/lib.rs` (adds the 3 modules, re-exports `QrCode`/`QrError`/`EcLevel`/`Version` — first public API surface)

## Verification

- `cargo test`: 41 tests pass, including format-info and version-info round trips read back directly from a real encoded matrix (not just the abstract BCH math), and `chosen_mask_is_never_worse_than_a_hardcoded_mask_zero` — proving the best-of-8 selection actually beats a naive fixed mask, not just that it runs.
- Manual smoke check: `QrCode::encode(b"...", EcLevel::Medium)` produces a real matrix (`version=1 size=21`) end-to-end.

## Real bug found and fixed here

`draw_alignment_pattern` originally reused the finder pattern's 0-indexed-range distance formula (`d.min(6-d)`, valid for an unsigned `0..=6` range) on the alignment pattern's *signed*, centered `-2..=2` range, where the correct formula is `2 - d.abs()`. The bug rendered every alignment pattern as a solid dark block instead of the correct concentric-ring pattern. It did not surface in this phase's own tests (round-trip self-consistency can't catch it — see `docs/MEMORY.md`'s Phase 7 entry for why) and was only caught once Phase 7's image-decoder needed the real ring shape to find anything.
