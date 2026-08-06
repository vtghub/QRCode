# Phase 1: Core math + spec tables

## Context

Everything downstream (encoding, decoding, error correction) rests on two foundations: GF(256) arithmetic (the field Reed–Solomon operates over) and the ISO/IEC 18004 constant tables (version capacities, EC block structure, alignment positions, format/version BCH). Getting these exactly right first, with strong tests, means every later phase can build on trusted primitives instead of re-deriving spec facts.

## Approach

- `error.rs`: single `QrError` enum (no `thiserror`) covering both encode- and decode-side failures, manual `Display`/`Error` impls.
- `version.rs`: validated `Version` (1-40) and `EcLevel` newtypes. `EcLevel::table_index()` (spec block-table order L/M/Q/H) is deliberately kept separate from `EcLevel::format_bits()` (the spec's non-sequential 2-bit format-info code) — conflating them is an easy, silent bug.
- `gf256.rs`: `exp`/`log`/`mul`/`div`/`inv` over GF(2^8), primitive polynomial `0x11D`, generator `α=2`. `mul`/`div`/`inv` are built from `exp`/`log` rather than touching the internal table directly, keeping one source of truth.
- `reed_solomon.rs`: `encode` (LFSR-style polynomial division) and `correct` (syndromes → Berlekamp–Massey → Chien search → Forney), operating on big-endian codeword byte arrays. `correct` re-verifies syndromes are zero before accepting a correction rather than ever returning a silently-wrong codeword.
- `tables.rs`: `ECC_CODEWORDS_PER_BLOCK`/`NUM_ERROR_CORRECTION_BLOCKS` tables (cross-checked against ISO Annex I and an independently-verified reference), `num_raw_data_modules`/`alignment_pattern_positions` closed forms, char-count-indicator widths, the alphanumeric charset, and format-info/version-info BCH encode+decode. References `segment::Mode` for `char_count_bits`, which doesn't exist until Phase 2 — this crate does not build standalone yet.

## Files touched

- `src/error.rs`, `src/version.rs`, `src/gf256.rs`, `src/reed_solomon.rs`, `src/tables.rs`
- `src/lib.rs` (minimal: declares only this phase's modules)

## Verification

- Does **not** compile standalone (`tables.rs` needs `segment::Mode`, landing in Phase 2) — expected per the phased branch plan.
- Once Phase 2 lands: `gf256`'s exp/log/mul/div/inv round-trip tests, `reed_solomon`'s exact match against ISO/IEC 18004 Annex I's published EC codewords for "01234567" v1-M plus correct-up-to-t/reject-beyond-t tests, and `tables`' format/version BCH round-trip + full 40-version × 4-level block-split self-consistency tests all pass (verified in the original build; re-verified at Phase 8).
