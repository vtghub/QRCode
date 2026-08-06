# Phase 6: Decode fast path (`decode_matrix`)

## Context

The encode side is done; decoding needs the same rigor. This phase builds and validates the entire bitstream/Reed-Solomon/segment-parsing pipeline in isolation from image geometry — deliberately, so that any bug here can't be confused with the (much harder) image-decoding problem Phase 7 adds on top.

## Approach

- `decode/format_version.rs`: reads format info (and, from Phase 7, version info) directly out of a raw grid at the same fixed positions `matrix.rs` writes them to, trying both redundant copies and relying on `tables::decode_format_info`'s BCH correction for up to 3 bit errors in whichever copy is used.
- `decode/segments.rs`: the bitstream-to-bytes inverse of `encoder.rs`'s segment writer — parses mode indicators, char-count indicators, and packed numeric/alphanumeric/byte/Kanji data back into the original bytes, including the Shift-JIS inverse transform for Kanji.
- `decode/mod.rs`: `decode_matrix` — determine version directly from grid size (no version-info reading needed for an already-known-good grid), unmask (XOR is its own inverse), de-interleave into RS blocks using `encoder::block_data_lengths` (the exact same split the encoder used, so the two directions can't drift), correct each block, then parse segments.

## Files touched

- `src/decode/format_version.rs`, `src/decode/segments.rs`, `src/decode/mod.rs` (this phase's version: `decode_matrix` + helpers only — `decode_image`/`decode_file`/`decode_bytes` land in Phase 7)
- `src/lib.rs` (adds `pub mod decode;`, re-exports `decode_matrix`/`DecodedQr`)

## Verification

- `cargo test`: 49 tests pass (default features), 47 (`--no-default-features`).
- `round_trips_across_every_version_and_level`: full `encode -> to_matrix() -> decode_matrix()` round trip across all 40 versions × 4 EC levels (160 combinations) — the single strongest correctness signal in the project, since segmentation, RS block split/interleave, matrix placement, and mask selection all have to agree exactly with their decode-side inverses for this to pass.
- `corrupted_codewords_within_ec_capacity_still_decode_correctly`: flips real data-module bits in an encoded matrix and confirms `reed_solomon::correct` recovers the original data, proving actual error *correction*, not just detection.
