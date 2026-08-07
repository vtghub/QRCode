# QRCode

A spec-complete QR Code (ISO/IEC 18004) encoder and decoder in Rust, built from scratch. See `README.md` for the pitch.

## Build & test

```bash
cargo build --release          # full build, encode + decode-from-image
cargo test --release           # unit tests (src/*.rs) + all integration behavior lives in-module

cargo build --release --no-default-features   # drops the `image` dependency: matrix/SVG encode + decode_matrix only
cargo test --release --no-default-features
```

Both configurations must build, pass `cargo clippy --all-targets -- -D warnings`, and pass `cargo fmt --check` — CI-worthy changes touch both. The `image-io` feature (default-on) is the only thing that differs between them.

Manual smoke test:
```bash
cargo run --example encode -- "https://example.com" /tmp/out.png
cargo run --example decode -- /tmp/out.png
```

Interactive browser UI (`web/`, a separate `qrcode-wasm` workspace member — see `web/README.md` for full setup):
```bash
web/build.sh && cd web && npm install && npm test   # automated in-browser round trip
```

## Module map

- `version.rs` — `Version` (1-40, validated) and `EcLevel` newtypes. `EcLevel::table_index()` (spec block-table order L/M/Q/H) is *not* the same as `EcLevel::format_bits()` (the spec's deliberately non-sequential 2-bit format-info code) — conflating them is an easy, silent bug.
- `tables.rs` — every ISO/IEC 18004 constant table and small closed form: EC-codewords-per-block / num-blocks tables (cross-checked against ISO Annex I and a verified reference in this module's tests), `num_raw_data_modules`/`alignment_pattern_positions` closed forms, char-count-indicator widths, the alphanumeric charset, and format-info/version-info BCH encode+decode.
- `gf256.rs` — GF(2^8) arithmetic (`exp`/`log`/`mul`/`div`/`inv`) for the field Reed–Solomon uses.
- `reed_solomon.rs` — RS `encode` (LFSR-style polynomial division) and `correct` (syndromes → Berlekamp–Massey → Chien search → Forney), operating on big-endian codeword byte arrays. `correct` returns `Err(ReedSolomonUncorrectable)` rather than ever silently returning a wrong "corrected" codeword — it re-verifies syndromes are zero before accepting.
- `bitstream.rs` — `BitWriter`/`BitReader`, MSB-first.
- `segment.rs` — `Mode` and the **optimal segmentation DP**: minimum-bit-cost split of input bytes into numeric/alphanumeric/byte/kanji segments, tracking per-mode packing sub-states (numeric groups of 3 digits/10 bits, alphanumeric pairs of 2 chars/11 bits) so the marginal cost of the *next* character is exact, not just the mode's flat cost. Cross-checked against brute force on exhaustive short strings in this module's tests. Kanji-mode eligibility is checked directly against the input bytes (valid Shift-JIS lead/trail byte ranges) — this crate does not transcode UTF-8 to Shift-JIS; callers wanting Kanji compaction must supply Shift-JIS bytes for those characters.
- `encoder.rs` — ties `segment.rs` + `tables.rs` + `reed_solomon.rs` + `bitstream.rs` together: auto version selection (smallest version that fits, scanning version ranges since the DP only needs rerunning when the char-count-indicator-width range changes), padding, RS block splitting/interleaving. `block_data_lengths` is `pub(crate)` specifically so `decode/mod.rs` can mirror the exact same split when de-interleaving — the two directions must never drift apart.
- `matrix.rs` — the module grid: function-pattern placement (finder/separator/timing/alignment/dark-module/format-info/version-info reservation) and, critically, `data_module_positions` — the **single shared zigzag traversal** both the encoder's writer (`place_data_bits`) and the decoder's reader (`read_data_bits`) use, so the two directions can't silently disagree on ordering.
- `mask.rs` — all 8 mask formulas plus the spec's 4 penalty rules, and `choose_and_apply_best_mask`, which actually evaluates all 8 (returning every mask's score, not just the winner's) rather than hardcoding one.
- `qrcode.rs` — public `QrCode::encode()`/`encode_with_min_version()`, tying encoder+matrix+mask together into a finished symbol. Also carries the encode-side step-by-step trace: `segments()` (the chosen segmentation, with bit costs), `mask_scores()` (all 8 candidates'), and small on-demand getters (`capacity_bits()`, `num_ec_blocks()`, etc.) for the web UI's "how this was encoded" panel.
- `render/svg.rs`, `render/raster.rs` — output formats. `raster.rs` is behind the `image-io` feature.
- `decode/mod.rs` — `decode_matrix` (the fast path: an already-known-good grid, e.g. from `QrCode::to_matrix()` — no image geometry involved) plus, behind `image-io`, `decode_image`/`decode_file`/`decode_bytes` (real photos: binarize → locate finder patterns → estimate version → build a perspective transform → sample the grid → defer to `decode_matrix`). `decode_matrix`/`decode_image` are thin wrappers around `decode_matrix_internal`/`decode_image_internal`, which always build a `DecodeTrace` (format-info copy used, parsed segments, per-block EC error counts, and — image path only — the binarized image + located finder-pattern coordinates in `ImageDecodeTrace`); `decode_matrix_verbose`/`decode_image_verbose` return it, the plain functions discard it. One code path per direction, so the two variants can't drift apart.
- `decode/format_version.rs` — read format-info/version-info directly out of a raw grid at fixed positions, trying both redundant copies (and reporting which one worked).
- `decode/segments.rs` — the bitstream-to-bytes inverse of `encoder.rs`'s segment writer; `parse_segments_verbose` also returns each segment's mode/byte-range/bit-cost.
- `decode/binarize.rs`, `decode/finder.rs`, `decode/perspective.rs`, `decode/alignment.rs` — behind `image-io`: grayscale+Otsu thresholding, 1:1:3:1:1-ratio finder-pattern detection (with vertical cross-verification and clustering), a closed-form projective transform (Heckbert-style unit-square-to-quadrilateral, plus general 3x3 inversion), and local alignment-pattern refinement.
- `web/wasm-bindings/src/lib.rs` — `wasm-bindgen` wrapper crate (`qrcode-wasm`, a separate workspace member) exposing `encode()`/`decode_rgba()` for the browser UI in `web/`. Every export is a thin call into the functions above — no encode/decode logic is duplicated. `decode_rgba` takes a raw RGBA pixel buffer rather than encoded image bytes so the browser's own `<canvas>` does all file-format decoding, sidestepping any question of whether `image`'s PNG/JPEG codec *parsing* path compiles cleanly to `wasm32-unknown-unknown` (in practice it does — see `docs/MEMORY.md`'s web-UI entry). Both exports also surface the crate's step-by-step trace (`QrCode::segments()`/`mask_scores()`, `DecodeTrace`) via small `#[wasm_bindgen]`-annotated JS-facing structs (`SegmentInfoJs`, `EcBlockInfoJs`, `FinderPatternJs`) — `Vec<T>` of these crosses the WASM boundary as a real JS array natively, no `serde`/JSON needed.
- `web/` — the static interactive test page itself (`index.html`/`style.css`/`app.js`, no framework, no bundler). See `web/README.md` for build/run/test instructions. The "Ask AI Assistant" chat UI is not this project's own code: it's `web/vendor/local-ai-chat-widget/` (see that directory's `VENDORED_FROM.md`), a vendored plain-file copy of the standalone [`vtghub/local-ai-chat-widget`](https://github.com/vtghub/local-ai-chat-widget) repo. `app.js`'s only AI-related job is `buildEncodeContext`/`buildDecodeContext` plus wiring `.getContext` on each `<local-ai-chat>` once at load — settings persistence, streaming, and conversation history all live in the widget.

## Known, documented limitations (not bugs)

- **Version 1 decode under strong perspective skew**: v1 has no alignment pattern, so the 4th homography correspondence point is a parallelogram-law estimate (`BR ≈ TR + BL − TL`), which is only exact for pure affine (no-perspective) distortion. Versions ≥2 use the real alignment pattern and handle genuine perspective skew correctly (see `decode/mod.rs::build_transform`'s doc comment).
- **Alignment-pattern search matches the inner light-dark-light triple, not all 5 rings**: the outer dark border sits directly against ordinary (effectively random) data modules and frequently merges into one oversized run, breaking any check that expects the border to be an isolated single-module-wide run. The center square flanked by light on both sides has no such problem. See `decode/alignment.rs`'s module doc.
- **Mask-selection penalty scoring omits format info**: the spec technically scores the final symbol including its 15 format-info bits; this crate scores before format info is written (which depends on the winning mask) since format info's tiny, fixed contribution doesn't change relative mask ranking. See `mask.rs::penalty_score`'s doc comment.
- **Binarization is global Otsu, not locally adaptive**: fine under uniform lighting (including this crate's own synthetic test images); a real photo under a strong lighting gradient is a known case a local/adaptive threshold would handle better. See `decode/binarize.rs`'s module doc.
- **No UTF-8→Shift-JIS transcoding for Kanji mode** — see `segment.rs` above.

## A real bug this project's own tests caught

`matrix.rs::draw_alignment_pattern` originally reused the finder pattern's 0-indexed-range distance formula (`d.min(6-d)`, valid for an unsigned `0..=6` range) on the alignment pattern's *signed*, centered `-2..=2` range, where the correct formula is `2 - d.abs()`. The bug rendered every alignment pattern as a solid dark block instead of the correct concentric-ring pattern. It didn't surface in encode-only tests or in `decode_matrix` round-trips, because both directions independently reconstruct the same (wrong) `is_function` layout from the version number alone and never visually re-derive it — encode and decode agreed with each other, just not with the spec. It surfaced only once `decode_image`'s alignment-pattern *search* needed the real ring shape to find anything. Worth remembering: structural round-trip tests validate self-consistency, not spec conformance — they can't catch a bug two sides of a pipeline both share.

## Conventions

- `edition = "2024"`. The root `qrcode` package is a standalone, independently publishable crate; it is *also* a Cargo workspace root (`[workspace] members = ["web/wasm-bindings"]`), so `web/wasm-bindings` can depend on it via a path dependency and share one `target/`/`Cargo.lock`. `Cargo.lock` is committed (unlike a typical bare library) because the workspace has a build deliverable (`qrcode-wasm`, compiled to `wasm32-unknown-unknown`) that benefits from reproducible builds; it doesn't affect consumers of the published `qrcode` library, who resolve their own lockfile regardless.
- Errors are a single `QrError` enum (`error.rs`) with manual `Display`/`Error` impls — no `thiserror`, in keeping with a dependency-light spec implementation. `unwrap()`/`expect()` are avoided in non-test code except where a prior validation step makes failure structurally impossible (documented inline where non-obvious).
- `image` (PNG/JPEG I/O + decode) is the `qrcode` crate's only dependency, gated behind the default-on `image-io` feature so a caller who only needs `to_matrix()`/SVG/`decode_matrix` can drop it with `--no-default-features`. (`web/wasm-bindings` is a separate package with its own small dependency set — `wasm-bindgen`, `console_error_panic_hook` — that doesn't apply to the main crate.)
- Tests favor exact spec-vector checks (ISO/IEC 18004 Annex I's worked example), brute-force cross-checks for the segmentation DP, and full encode→decode round trips across the entire version×EC-level grid (160 combinations) over ad hoc unit assertions — these are what actually caught the alignment-pattern bug above and several off-by-one errors during development.
- Doc comments (`///`) are concentrated on non-obvious algorithms/invariants (the DP's per-mode sub-states, the RS Forney-formula sign convention, the shared zigzag traversal, the alignment-pattern search's light-dark-light rationale) rather than restating what a well-named function already says.
