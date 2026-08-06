# Phase 2: Bitstream + optimal segmentation

## Context

This is the first of the plan's headline "deficiency fixes": naive QR encoders emit everything as byte mode, even long digit or uppercase-text runs that numeric/alphanumeric mode would pack far more densely. Fixing that properly requires a real optimal-segmentation algorithm, not a greedy heuristic — this phase builds it and proves it optimal by brute force before anything else depends on it.

## Approach

- `bitstream.rs`: `BitWriter`/`BitReader`, MSB-first — the primitive every later bit-packing phase (encoder, decoder) builds on.
- `segment.rs`: `Mode` enum (Numeric/Alphanumeric/Byte/Kanji) and a dynamic program that finds the true minimum-bit-cost split of input bytes into mode segments. The DP tracks 7 "channels": a flat Byte channel, a flat Kanji channel, 3 Numeric sub-states (position within the current 3-digit/10-bit packing group), and 2 Alphanumeric sub-states (position within the current 2-char/11-bit pair) — because the *marginal* cost of the next character depends on where it falls within its mode's packing group, not just the mode itself. Kanji-mode eligibility is checked directly against input bytes' valid Shift-JIS lead/trail ranges; this crate does not transcode UTF-8 to Shift-JIS, so callers wanting Kanji compaction must supply Shift-JIS bytes for those characters.
- Cross-checked against brute force over all mode-segmentations of exhaustive short test strings (length 0-5 over a mixed alphabet) — this is what actually proves the DP optimal rather than merely plausible.

## Files touched

- `src/bitstream.rs`, `src/segment.rs`
- `src/lib.rs` (adds `mod bitstream; mod segment;`)

## Verification

- The crate now builds standalone for the first time (`tables.rs`'s `segment::Mode` dependency is satisfied) — `cargo build` succeeds.
- `cargo test`: 25 tests pass, including `segment::tests::matches_brute_force_on_exhaustive_short_strings` (the DP's answer matches brute-force optimal for every test string) and `bitstream::tests::*` (write/read round trips, alternating pad-byte pattern).
