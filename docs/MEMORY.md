# Project Memory

A running, phase-by-phase log of what was built, key decisions, and notable bugs found (and fixed) while building the QR Code encoder/decoder. Appended to once per phase — read top-to-bottom for the project's actual build order and reasoning.

See also: `CLAUDE.md` (module map + conventions), `docs/plans/` (per-phase plan docs), `docs/diagrams/` (architecture, feature map, request flow — updated alongside this log).

---

## Phase 0 — Scaffolding (2026-08-06)

**Built:** `Cargo.toml` (edition 2024, `image` crate behind a default-on `image-io` feature), `.gitignore`, `.github/workflows/ci.yml` (fmt + clippy + build/test for both feature configurations).

**Key decision:** Keep the crate dependency-light by design — `image` is the *only* external dependency, and it's optional. This was chosen upfront (not retrofitted) so every later phase would default to hand-rolling spec logic (GF(256), Reed–Solomon, bitstream, geometry) rather than reaching for a crate, matching the goal of a genuinely from-scratch spec implementation.

**Bugs found:** none (no logic yet).

---

## Phase 1 — Core math + spec tables (2026-08-06)

**Built:** `error.rs` (`QrError` enum), `version.rs` (`Version`/`EcLevel`), `gf256.rs` (GF(2^8) `exp`/`log`/`mul`/`div`/`inv`), `reed_solomon.rs` (`encode` + `correct`), `tables.rs` (spec constant tables + format/version BCH).

**Key decisions:**
- Spec block tables (`ECC_CODEWORDS_PER_BLOCK`, `NUM_ERROR_CORRECTION_BLOCKS`) were cross-checked against an independently verified reference and against ISO/IEC 18004 Annex I's worked example before trusting them — transcribing a 40-version × 4-level table from memory carries real risk of a silent error, so every entry is validated by a self-consistency test (`ec * blocks + data == total_codewords` for all 160 combinations) plus exact known-answer checks for version 1 (all 4 levels) and version 40-L's well-known 2953-byte capacity.
- `reed_solomon::correct` treats "more errors than the block can correct" as a hard error (`ReedSolomonUncorrectable`) rather than ever returning a plausible-looking wrong codeword — it re-verifies syndromes are all-zero after correction before accepting.
- `EcLevel::table_index()` vs `EcLevel::format_bits()` were kept as two distinct methods on purpose: the spec orders the block-structure tables L/M/Q/H but assigns the 2-bit format-info code non-sequentially (`L=01, M=00, Q=11, H=10`) — a single shared mapping would silently corrupt one or the other.

**Bugs found:** none in this phase's own logic (the `tables.rs` transcription was validated correct against the reference on first pass — see Phase 1's plan doc for the verification method used).

---

## Phase 2 — Bitstream + optimal segmentation (2026-08-06)

**Built:** `bitstream.rs` (`BitWriter`/`BitReader`, MSB-first), `segment.rs` (`Mode` enum + the optimal-segmentation DP).

**Key decision:** The DP tracks 7 "channels" (Byte, Kanji, 3 Numeric sub-states, 2 Alphanumeric sub-states) rather than just 4 (one per mode), because the marginal bit cost of the next numeric/alphanumeric character depends on its position within the current packing group (digits: 4,3,3,4,3,3,... bits; alphanumeric: 6,5,6,5,... bits) — a 4-state DP would either double-count header costs or get the marginal cost wrong at group boundaries. This was verified, not just reasoned about: a brute-force cross-check over every mode-segmentation of exhaustive short test strings confirmed the DP's answer is optimal, not merely plausible.

**Milestone:** this is the first phase where the crate builds standalone — `tables.rs`'s dependency on `segment::Mode` (declared in Phase 1, unresolved until now) is satisfied. 25 tests pass.

**Bugs found:** none.

---

## Phase 3 — Encoder pipeline (2026-08-06)

**Built:** `encoder.rs` — version auto-selection, bitstream packing per mode, terminator/padding, RS block splitting, interleaving.

**Key decisions:**
- Version selection is a single increasing scan (not a fixed-point loop): because char-count-indicator ranges are monotonic in version, the segmentation DP only needs re-running when the scan crosses into a new range, and by the time the scan reaches the winning version its cached DP result is already correct for that version's range — no separate re-check needed.
- `block_data_lengths` (the per-block data-codeword split) is exposed `pub(crate)` specifically so the decoder can mirror the identical split when de-interleaving in Phase 6 — the two directions must never independently compute this and drift apart.

**Bugs found:** none. Verification here (near-capacity encode across all 160 version×level combinations) was the first test to exercise the full spec block table end-to-end, not just the small versions Annex I's worked example covers — it passed clean, giving strong confidence in Phase 1's table transcription.
