# Phase 3: Encoder pipeline

## Context

With segmentation, bit-level I/O, Reed–Solomon, and spec tables all in place, this phase ties them into the actual data-codeword pipeline: pick the smallest version that fits, pack the bitstream, pad, split into RS blocks, and interleave — the exact byte sequence a QR matrix's data area is built from.

## Approach

- `choose_version_and_segments`: scans versions from a caller-supplied minimum upward, running the segmentation DP at most once per version *range* (1-9/10-26/27-40) since ranges are monotonic in version — no separate fixed-point re-check needed, a single increasing scan suffices.
- Packing functions per mode (`pack_numeric`/`pack_alphanumeric`/`pack_byte`/`pack_kanji`), including the spec Annex H Shift-JIS-to-13-bit transform for Kanji.
- Terminator (up to 4 zero bits, only as many as fit) + alternating `0xEC`/`0x11` padding to fill capacity.
- `split_into_blocks`/`block_data_lengths`: even data-codeword distribution across blocks per the spec's group1/group2 convention (extra codewords go to trailing blocks). `block_data_lengths` is `pub(crate)` specifically so the decoder (Phase 6) can mirror the exact same split when de-interleaving.
- `interleave`: round-robin one codeword per block, matching the spec's read order.

## Files touched

- `src/encoder.rs`
- `src/lib.rs` (adds `mod encoder;`)

## Verification

- `cargo test`: 31 tests pass, including exact match against ISO/IEC 18004 Annex I's interleaved codeword sequence for "01234567" v1-M, and `every_version_and_level_can_encode_near_capacity_data` — encodes near-capacity data across all 40 versions × 4 EC levels, validating the entire block-table/split/interleave logic across the full parameter space (not just the small versions Annex I covers).
