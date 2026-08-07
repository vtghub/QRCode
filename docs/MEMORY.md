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

---

## Phase 4 — Matrix construction + masking (2026-08-06)

**Built:** `matrix.rs` (function patterns + shared zigzag `data_module_positions`), `mask.rs` (8 mask formulas + 4 penalty rules + best-of-8 selection), `qrcode.rs` (public `QrCode`). First phase with a complete, callable encode API — `QrCode::encode(b"...", EcLevel::Medium)` produces a real 21x21 v1 matrix end-to-end.

**Key decision:** `data_module_positions` is deliberately the *only* place the zigzag data-placement order is defined, called by both the encoder's writer and (from Phase 6) the decoder's reader — a shared traversal instead of two independently-written ones that could silently drift apart.

**Bug found and fixed:** `draw_alignment_pattern` reused the finder pattern's 0-indexed-range distance formula (`d.min(6-d)`) on the alignment pattern's *signed*, centered `-2..=2` range, where the correct formula is `2 - d.abs()`. This rendered every alignment pattern as a solid dark block instead of the correct concentric-ring pattern. It passed every test *in this phase* — round-trip self-consistency tests can't catch it, because both the encoder's writer and (later) the decoder's reader independently reconstruct the same *wrong* `is_function` layout from the version number and never visually re-derive the correct shape; they agree with each other, just not with the spec. It was only caught in Phase 7, once the image decoder's alignment-pattern *search* needed the real ring shape to find anything against a rendered image. Worth remembering for future work: structural round-trip tests validate self-consistency, not spec conformance.

---

## Phase 5 — Rendering: SVG + PNG (2026-08-06)

**Built:** `render/svg.rs` (zero-dependency), `render/raster.rs` (behind `image-io`), `render/mod.rs`.

**Key decision:** Kept the `image` crate as the *only* dependency and made sure it's provably optional — `cargo test --no-default-features` was run alongside the default build from this phase onward specifically to catch any accidental leakage of the feature gate (e.g. an un-gated `use image::...` that would break the minimal build). Both configurations passed clean (44 vs. 42 tests, the 2-test difference being exactly the raster-only tests compiled out).

**Bugs found:** none.

---

## Phase 6 — Decode fast path (2026-08-06)

**Built:** `decode/format_version.rs` (format info read-back), `decode/segments.rs` (bitstream-to-bytes), `decode/mod.rs`'s `decode_matrix` (the fast path — no image geometry, just a known-good grid).

**Key decision:** `decode_matrix` determines version directly from grid *size* (`17 + 4v`), not by reading version-info bits — for an already-sampled grid the size is authoritative and free, so there's no reason to pay for a BCH read the caller doesn't need. (Version-info reading is added in Phase 7 purely as a cross-check for the image path, where geometric estimation can be off by one version step.)

**Milestone — the project's strongest correctness signal:** `round_trips_across_every_version_and_level` runs a full `encode -> to_matrix() -> decode_matrix()` round trip across all 40 versions x 4 EC levels. This is what actually validates the entire pipeline end-to-end (segmentation, RS split/interleave, matrix placement, mask selection, and their exact decode-side inverses all have to agree) — passing here is much stronger evidence of correctness than any single unit test, and it passed clean on the first attempt built on the already-tested Phase 1-5 primitives.

**Bugs found:** none in this phase's own logic — but this is the phase whose tests would have caught Phase 4's alignment-pattern bug had it affected data correctness (it didn't, since both directions shared the same wrong `is_function` layout consistently; see Phase 4's entry).

---

## Phase 7 — Image decode (2026-08-06)

**Built:** `decode/binarize.rs` (grayscale + Otsu threshold), `decode/finder.rs` (1:1:3:1:1 finder-pattern scan + clustering + ordering), `decode/perspective.rs` (closed-form projective transform + 3x3 inversion), `decode/alignment.rs` (alignment-pattern refinement), and `decode_image`/`decode_file`/`decode_bytes` in `decode/mod.rs`. The hardest phase — and the one that found the most real bugs, several of them pre-existing from earlier phases that self-consistency tests structurally couldn't catch.

**Key decisions:**
- The 4th homography correspondence point (beyond the 3 finder centers) is the refined alignment-pattern center for versions >= 2, or a parallelogram-law estimate (`BR ~= TR + BL - TL`) for version 1 (which has no alignment pattern) — an intentional, documented accuracy tradeoff: version 1 only handles pure-affine distortion correctly, not genuine perspective skew.
- Alignment-pattern detection matches only the *inner* light-dark-light triple, not all 5 rings — the outer border merging with adjacent data modules broke a stricter check (see bugs below).
- Version >= 7 gets a version-info cross-check (`read_version_info`) against the geometric size estimate, since photo geometry can plausibly be off by one version step in a way an already-known-good grid (Phase 6) never is.

**Bugs found and fixed (this phase found more real bugs than all previous phases combined — expected, since it's the first phase to touch real geometry/image noise rather than exact synthetic data):**
1. `build_transform`'s final transform composition divided already-correct image-space pixel coordinates by `size` a second time — leftover from an earlier incorrect derivation. Caught immediately by the first image-decode test (garbage sample positions -> `FormatInfoUnrecoverable`, not a subtle wrong answer).
2. Alignment-pattern search tolerance was self-relative (derived from the candidate window's own average) instead of anchored to the already-known `module_size` — far too permissive against effectively-random surrounding data modules.
3. Alignment-pattern search originally required all 5 rings to be isolated, correctly-sized runs; the outer border routinely merges with adjacent data modules into one oversized run. Redesigned around the inner 3 runs only.
4. Otsu threshold tie-breaking picked the first threshold achieving max between-class variance, which for a real bimodal histogram (a gap between clusters) lands right at the edge of one cluster instead of the middle of the gap — fixed to return the midpoint of the two class means.
5. **Phase 4's `draw_alignment_pattern` distance-formula bug** (signed vs. unsigned range) was finally caught here — see Phase 4's entry above. This is the clearest illustration in the whole project of why round-trip self-consistency tests aren't sufficient on their own: it took a consumer that visually re-derives the *correct* spec shape (the image decoder's pattern search) to expose a bug both sides of the encode/decode pipeline had silently agreed on.

**Takeaway carried into the rest of the project:** structural/round-trip tests prove internal consistency; only a test that independently re-derives the spec's actual expected shape (a known-answer test, or — as it turned out — a real consumer like the image decoder) proves spec conformance.

---

## Phase 8 — Polish (2026-08-06)

**Built:** `CLAUDE.md` (module map, documented limitations, the alignment-pattern bug retrospective, conventions), `README.md` (pitch, architecture, installation, usage), `examples/encode.rs` + `examples/decode.rs` (CLI smoke tests, both degrade gracefully under `--no-default-features`).

**Key decision:** No source changes beyond dropping the crate doc comment's phase-progress note — by this point the implementation has been complete and fully tested since Phase 7; this phase is purely making the finished project legible to the next reader (human or AI).

**Final verification (release gate):** `cargo fmt --check` clean; `cargo clippy --all-targets -- -D warnings` clean in both feature configurations; `cargo test --all-targets` — 60 passed (default), 47 passed (`--no-default-features`); manual end-to-end smoke test via the CLI examples (`encode` then `decode`) recovers the exact original text through a real PNG round trip.

**Project totals across all 8 phases:** 5 real bugs found and fixed (1 originating in Phase 4 — the alignment-pattern distance formula, only caught 3 phases later in Phase 7; 4 originating in Phase 7 itself — homography normalization, Otsu tie-breaking, and two alignment-pattern search issues). The Phase 4 bug is the headline lesson of the project: round-trip self-consistency tests validate that two sides of a pipeline agree with *each other*, not that either agrees with the spec.

**Next step:** merge `develop` into `main` (final step of the project-level plan).

---

## Feature — Interactive web UI (WASM) (2026-08-06)

**Built:** `web/wasm-bindings` (`qrcode-wasm`, a new Cargo workspace member wrapping the crate for the browser via `wasm-bindgen`) and `web/` (a static, framework-free HTML/CSS/JS page with Encode and Decode tabs). Root `Cargo.toml` gained a `[workspace]` table; `Cargo.lock` is now committed (previously gitignored) since the workspace has a real build deliverable that benefits from reproducibility.

**Key decisions:**
- `decode_rgba(width, height, pixels)` takes a *raw RGBA pixel buffer*, not encoded image bytes. The browser's `<canvas>.getImageData()` does all file-format decoding (PNG/JPEG/webcam frame) natively, so the WASM side never calls into `image`'s PNG/JPEG *parsing* path at all — only `RgbaImage::from_raw` (in-memory buffer construction). This was a deliberate risk-avoidance choice going in, not a fix for a problem hit during implementation.
- Verified empirically that it wasn't actually necessary to be this cautious: `cargo build -p qrcode-wasm --target wasm32-unknown-unknown --release` with the full `image-io` feature (pulling in `png`, `zune-jpeg`, `flate2`, `miniz_oxide`) compiled cleanly on the first attempt, no C-toolchain issues. The raw-pixel design is still kept, since it's simpler and avoids compiling unused codec code into the shipped `.wasm` regardless.
- PNG export needed no Rust-side image encoding either: the frontend rasterizes the already-returned SVG via a `<canvas>` and uses the browser's native `canvas.toBlob('image/png')` — the wasm API surface stays at exactly 2 functions (`encode`, `decode_rgba`).
- Every wasm export is a thin wrapper calling straight into already-tested crate functions (`QrCode::encode`, `render::svg::to_svg`, `decode::decode_image`) — no encode/decode logic is duplicated in Rust or reimplemented in JS.

**Verification:** a committed Playwright smoke test (`web/tests/smoke.mjs`, dev-only, not wired into CI to keep CI simple — building/clippy-checking the wasm crate is) drives a real Chromium instance through an actual encode → render-to-PNG-in-page → upload-to-Decode-tab → decode round trip. All assertions pass, zero console errors. This is a genuine in-browser, in-WASM check, not a Rust unit test standing in for one.

**Bugs found:** one minor CSS layout bug (the Decode tab inherited the Encode tab's 2-column grid meant for its text-controls/QR-preview split, leaving a large empty gap since Decode only has one column of content) — caught immediately via a screenshot during manual verification, fixed with a `.single-column` grid modifier. No Rust-side bugs; the wasm bindings are thin enough (two functions, no logic) that there was little surface for one.

---

## Feature — Step-by-step "how this was encoded/decoded" trace (2026-08-06)

**Built:** new public API on the `qrcode` crate exposing intermediate values every encode/decode already computes but previously discarded — per-segment bit costs (`SegmentInfo`, shared by both directions), all 8 candidate masks' penalty scores (not just the winner), per-Reed-Solomon-block error-correction counts (`EcBlockReport`), which of the 2 redundant format-info copies was used, and (image decode only) the binarized image plus the 3 located finder patterns' coordinates (`ImageDecodeTrace`). Threaded through `qrcode-wasm` and rendered in `web/` as a new `<details open>` "How this was encoded/decoded" panel under each tab's result.

**Key decisions:**
- Went for the deep option deliberately (confirmed with the user via clarifying questions) rather than just labeling already-shown fields: the whole point was for the panel to be *informative*, not decorative — e.g. actually showing all 8 masks' scores side by side, not just "mask 6 was chosen."
- `decode_matrix`/`decode_image` were refactored into thin wrappers around new `decode_matrix_internal`/`decode_image_internal` functions that *always* compute the trace; `decode_matrix`/`decode_image` just discard it. This means there's exactly one code path per decode direction — a `_verbose` variant that duplicated the pipeline's logic would risk silently drifting from the plain variant over time, the same class of bug this project's own `CLAUDE.md` warns about elsewhere (two sides of a pipeline agreeing with each other but not with the spec).
- `ImageDecodeTrace` is plain data (`usize`/`f64`/`Vec<bool>` fields, no `image`-crate types) even though only `decode_image` populates it, so the struct itself needs no `#[cfg(feature = "image-io")]` gate — only the two functions that build one do. Keeps `DecodeTrace`'s shape identical across both feature configurations.
- No new dependencies in `qrcode-wasm`: `wasm-bindgen` natively supports `Vec<T>` return values for `#[wasm_bindgen]`-annotated structs, so the new `SegmentInfoJs`/`EcBlockInfoJs`/`FinderPatternJs` cross the WASM boundary as real JS arrays of objects — no `serde`/JSON string round-trip needed.
- Segment `start`/`end` are UTF-8 *byte* offsets (mirroring the Rust side's `&[u8]`), not JS string indices — `app.js`'s `segmentText()` helper re-encodes via `TextEncoder`/`TextDecoder` before slicing so multi-byte characters wouldn't misalign the highlighted substring (an easy, silent bug this project's Kanji/UTF-8 handling made worth being careful about even though the UI's own text input is typically ASCII).
- The decode-side finder-pattern overlay reuses the binarized image (returned as a flat 0/255 byte array) rather than the original photo, so the same canvas shows *both* what the thresholding pass produced *and* where pattern search found the 3 finder patterns — one visual instead of two.

**Verification:** 63/49 tests passing (+3/+2 new: a mask-score cross-check, an encode/decode segment-trace round-trip agreement check, and an `ImageDecodeTrace` sanity check), `cargo fmt`/`clippy` clean in both feature configs plus the wasm target, and the Playwright smoke test extended from 5 to 7 assertions (segment list + 8 mask-score bars on encode; finder-pattern canvas + EC-block table on decode). Manually screenshotted in both light and dark color schemes to confirm the new panels read correctly against the existing theme-aware CSS.

**Bugs found:** the `<details>` element defaulted to collapsed, which contradicted the user's actual request (a panel that "appears... no extra interaction needed") — caught via a screenshot during manual verification, fixed by adding the `open` attribute so both trace panels render expanded by default while staying collapsible.

---

## Feature — Explanatory text in the encode/decode trace panels (2026-08-06)

**Built:** a follow-up to the step-by-step trace feature above — the panels showed real numbers but no explanation of what they meant. Added a short plain-English paragraph under each of the 4 encode/4 decode step headings (what segmentation/capacity/block-layout/masking or finder-patterns/format-info/error-correction/segments actually are and why they matter), a `title` tooltip on every mode badge explaining that mode's packing ratio and charset, and small derived stats (characters + bits-per-character per segment; the winning mask's percentage improvement over the worst candidate).

**Key decision:** No new Rust/WASM API needed — every value used (mode names, bit costs, mask scores, EC block data) was already returned by the existing `EncodeResult`/`DecodeResult`; this was purely a `web/app.js`/`web/style.css` presentation change (a `MODE_EXPLANATION` lookup table plus static per-step copy, computed/interpolated where a number makes the explanation concrete, e.g. "scores N% lower than the worst candidate").

**Process note:** implemented directly on `main` by mistake initially (skipped creating a feature branch) — caught before committing via `git status`, fixed by stashing the changes, branching `feature/trace-step-explanations` from `develop`, and popping the stash there, keeping the project's git-flow convention intact.

**Verification:** all 63/49 Rust tests still pass (unaffected — no Rust changed), `cargo fmt`/`clippy` clean, and the Playwright smoke test's existing 7 assertions still pass (segment list/mask rows/finder canvas/EC table selectors are unchanged, just with more surrounding text). Manually screenshotted both tabs to confirm the new explanatory paragraphs render correctly alongside the existing data.

**Bugs found:** none.

---

## Feature — "Ask AI Assistant" chat via local Ollama (2026-08-07)

**Built:** a conversational follow-up-question box added to both "How this was encoded/decoded" panels, backed entirely by a local [Ollama](https://ollama.com) instance the user runs themselves — a shared settings panel (`#ai-settings`: endpoint, model, a "Check connection" button that lists installed models via `/api/tags`), and per-tab chat UI that POSTs to `{endpoint}/api/chat` with a system message built from the current result's own trace data as context.

**Key decisions:**
- Explicitly *not* a hosted-API-key chatbot: the user was asked via a clarifying question, and chose their already-running local Ollama over shipping a client-side API key (unsafe to expose, real per-question cost, and a mismatch with this project's "static, no backend" design). Ollama fits that design perfectly — it's a local HTTP server, so the browser calls it directly with `fetch()`, no new server for this project to host, no API key at all.
- No Rust/WASM changes needed: every value the assistant needs as context was already returned by `EncodeResult`/`DecodeResult` from the earlier trace feature.
- The chat DOM (`.ai-assistant`) lives as a *sibling* of `#encode-trace-body`/`#decode-trace-body`, not inside it — those divs get wholesale `innerHTML =` replaced on every re-encode/re-decode, which would otherwise wipe out an in-progress conversation's DOM on every keystroke.
- The conversation resets whenever a fresh result lands (`resetAiChat` runs at the end of every render/hide path) — a new result means the previous conversation's injected context is stale, so starting clean is more correct than silently answering follow-ups against outdated data.
- `FinderPatternJs`'s `x`/`y`/`moduleSize` are prototype getters, not own enumerable properties, so `JSON.stringify()` on one silently produces `"{}"` — caught before it shipped by actually building the AI context string and eyeballing it; fixed with a small `finderStr()` formatter instead of relying on `JSON.stringify`.

**Verification:** all 63/49 Rust tests still pass (no Rust changed), `cargo fmt`/`clippy` clean, Playwright smoke test extended to 10 checks (3 new: settings panel present, both tabs' chat starts correctly disabled). This sandbox has no Ollama instance, so a real model reply couldn't be exercised end-to-end here — manually verified instead that the input enables once a model name is set, "Check connection" and a chat send both fail *gracefully* against the (expectedly) unreachable local Ollama (clear inline error, pending bubble cleaned up, input re-enabled, zero unhandled exceptions), and settings/chat state survive a real encode→decode round trip. The user will do the first live chat-reply verification on their own machine, where Ollama is actually running.

**Bugs found:** the `JSON.stringify` issue above, caught before shipping by building and reading the actual context string rather than assuming the serialization worked. The git-flow branch-creation slip from the previous feature (editing directly on `main`) was not repeated — `feature/ollama-ai-assistant` was created from `develop` before any files were touched this time.

---

## Feature — Streaming AI replies + persistent chat history (2026-08-07)

**Built:** two follow-up requests on the AI Assistant feature — replies now stream token-by-token instead of waiting for the full response, and conversation history now survives a re-encode/re-decode (previously it silently reset on every keystroke-triggered re-render). Added a **Clear chat** button per tab since state no longer resets implicitly.

**Key decisions:**
- `resetAiChat` (clear-everything-on-every-render) was split into `primeAiContext` (context only, called on every render, leaves history alone) and `clearAiChat` (the old full reset, now only reachable via the new explicit button) — a render-time side effect silently discarding user data (an in-progress conversation) is exactly the kind of implicit behavior worth splitting into something explicit.
- Streaming parses Ollama's newline-delimited JSON response manually (`res.body.getReader()` + `TextDecoder`, buffering an incomplete trailing line across reads) rather than reaching for a library — consistent with this project's dependency-light conventions, and NDJSON parsing is genuinely this simple.

**Verification — a real step up from the previous feature's testing:** the previous AI Assistant feature could only exercise the *unreachable*-Ollama error path in this sandbox (no live Ollama here). This time, a tiny local Node HTTP server was stood up mid-verification to actually mimic Ollama (`/api/tags` + a real NDJSON-streaming `/api/chat`, with the CORS headers a real `OLLAMA_ORIGINS`-configured Ollama would send) — letting the streaming parser and persistence be verified against real behavior rather than just "fails gracefully": the assistant bubble's text partway through a stream was confirmed to be a strict prefix of the final text (proving genuinely incremental rendering), the final text matched exactly, and a second question's actual outgoing request body was inspected and shown to contain the full prior conversation (system context + first Q&A + new question) — proving history reaches the model, not just the DOM. Also confirmed via a real encode→re-encode round trip that the chat log survives text edits, and that Clear chat empties it. All 63/49 Rust tests still pass (no Rust changed), `cargo fmt`/`clippy` clean, Playwright smoke test now at 11 checks (1 new: Clear-chat button presence).

**Bugs found:** none — the fake-Ollama harness built for this feature's verification is itself a reusable trick worth remembering for any future AI-Assistant-adjacent change in this sandbox (no real Ollama available, but a few dozen lines of `node:http` reproduces enough of its contract to test against).

---

## Feature — Extract the AI Assistant into `vtghub/local-ai-chat-widget` (2026-08-07)

**Built:** the "Ask AI Assistant" chat (settings panel + per-tab streaming chat, built over the previous two features) was pulled out of `web/app.js`/`web/index.html` entirely and rebuilt as a standalone, reusable component in its own new public GitHub repo, [`vtghub/local-ai-chat-widget`](https://github.com/vtghub/local-ai-chat-widget) — two dependency-free Web Components (`<local-ai-settings>`, `<local-ai-chat>`), zero build step, zero runtime dependencies. Backend scope was broadened past Ollama-only to any OpenAI-chat-completions-compatible endpoint (LM Studio, vLLM, llama.cpp's server, hosted APIs with a key) via a small adapter interface both backends implement identically. The new repo is vendored back into QRCode as a plain file copy at `web/vendor/local-ai-chat-widget/`.

**Key decisions:**
- Confirmed via clarifying questions rather than assumed: new separate repo (not a subdirectory/npm package), public, GitHub-only distribution (no npm publish — vendoring recommended over a live cross-origin `<script src>` or git submodule, to keep both consuming projects fully self-contained/offline-capable), plain Web Components (no framework), and the broadened backend scope.
- The `.getContext = () => string` pull-based design (called fresh before every send) replaces the original `primeAiContext`/`resetAiChat` push-based pattern from the prior feature — QRCode's `app.js` now just points `.getContext` at a closure reading `lastEncodeResult`/`lastDecodeResult` once at load, instead of re-priming context on every render. A deliberate simplification identified during the extraction, not a like-for-like port.
- One shared `<local-ai-settings group="qr">` still drives both tabs' `<local-ai-chat>` instances, exactly as before — now via the widget's own `group`-namespaced `localStorage` + `window` `CustomEvent` broadcast (`settings-store.js`) rather than QRCode-specific globals.
- `web/app.js`'s surviving AI-related surface shrank from ~200 lines (settings wiring, NDJSON streaming parser, bubble rendering, history management) to ~10 (two `getContext` closures) — everything else is now the widget's problem, and Playwright's shadow-DOM-piercing behavior (confirmed empirically while building the widget's own test suite) meant no new testing technique was needed on the QRCode side, just scoped locators (`page.locator("#encode-ai-chat").locator("#input")`) once two `<local-ai-chat>` instances share the same internal shadow ids.
- Script load order matters and was verified, not assumed: the widget's `index.js` (which calls `customElements.define()`, synchronously upgrading any already-parsed `<local-ai-chat>`/`<local-ai-settings>` elements) is loaded via a `<script type="module">` tag *before* `app.js`'s, so `app.js`'s `.getContext` assignment always lands after upgrade — avoiding the classic Custom Elements gotcha where a property set before upgrade gets clobbered by the constructor.

**Verification:** widget repo: 14/14 Playwright smoke-test assertions (two fake NDJSON/SSE servers, covering both adapters, streaming, persistence, and settings-driven-multiple-instances) plus both `examples/*.html` manually screenshotted. QRCode side: all 63/49 Rust tests still pass (no Rust changed), `cargo fmt`/`clippy` clean, `web/tests/smoke.mjs`'s Playwright suite still 11/11 with the updated shadow-DOM-aware locators, and the built page manually screenshotted (AI settings panel expanded) to confirm the vendored widget inherits QRCode's `--bg`/`--fg`/`--accent`/`--border` theme correctly via the new `--local-ai-*` CSS custom property mapping, with the pre-existing trace panels rendering unaffected alongside it.

**Live verification (2026-08-07, user's own machine):** every prior AI Assistant feature in this project could only be verified against a fake/absent Ollama in this sandbox — this is the first time the actual live round trip was confirmed. The user cloned `main`, built, and served `web/` locally with a real Ollama instance running, set a model in the settings panel, clicked "Check connection" successfully, and asked a question that returned a real streamed model reply through the vendored widget. Confirms the full chain end-to-end: `<local-ai-settings>` reading/persisting real settings, `<local-ai-chat>`'s `.getContext()` pull correctly picking up `buildEncodeContext`/`buildDecodeContext` from `app.js`, the Ollama adapter's NDJSON streaming parse against a real (not faked) server, and the theme/layout rendering correctly outside this sandbox's headless-Chromium environment.

Getting to this point surfaced one non-code snag worth remembering: the user's first local test showed no difference from before extraction, and `git status`/`git branch` both looked correct ("up to date with origin/main", clean tree) — the actual problem was a stale local remote-tracking ref (`origin/main` hadn't been re-fetched since the extraction was pushed), so `git status`'s "up to date" was comparing against outdated knowledge of the remote, not the true tip. `git log --oneline -1` (or checking for `web/vendor/` and the `<local-ai-*>` tags directly in `index.html`) is the reliable way to confirm a checkout's actual commit versus trusting `git status`'s remote-comparison line, which only reflects the last fetch.

**Bugs found:** one, caught in the widget repo's own test suite before it was ever vendored into QRCode — `#clear` ("Clear chat") was `disabled` in the template markup and never re-enabled in `_applySettings()` (only `#input`/`#send` were wired), so `page.click("#clear")` timed out. Fixed by adding the missing `this._el("clear").disabled = !enabled;` line. Worth noting as validation that porting a feature into a from-scratch component, even from working reference code, can silently drop a line the old code had.
