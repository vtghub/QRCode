# Feature: Interactive web UI for testing encode/decode

## Context

The crate was fully implemented and tested (`cargo test`, two CLI examples) but had no interactive way to try it. The user asked for a website, added to the repo, to test encode/decode interactively — and confirmed three architecture decisions up front: run the real Rust crate in-browser via WebAssembly (no backend server to deploy), plain HTML/CSS/vanilla JS (no framework/build tooling beyond the WASM compile), and decode should support both file upload and live webcam capture.

## Approach

**Workspace conversion.** The root `Cargo.toml` gained a `[workspace]` table listing `web/wasm-bindings` as a member (the existing `[package]` automatically becomes the workspace's root package — no path changes to any existing source). `Cargo.lock` is now committed (previously gitignored, per typical library convention) since the workspace has a real build deliverable (`qrcode-wasm` compiled to `wasm32-unknown-unknown`) that benefits from reproducible builds.

**`web/wasm-bindings`** (`qrcode-wasm`, `crate-type = ["cdylib"]`) is a thin `wasm-bindgen` wrapper — a path dependency on the root crate, not a reimplementation. Two exports, each calling straight into already-tested crate functions:
- `encode(text, level) -> EncodeResult { svg, version, size, mask }` — `QrCode::encode` + `render::svg::to_svg`.
- `decode_rgba(width, height, pixels) -> DecodeResult { version, level, mask, text }` — builds `image::RgbaImage::from_raw` → `DynamicImage::ImageRgba8` → `decode::decode_image`. Taking a *raw pixel buffer* rather than encoded image bytes was the key design decision: the browser's own `<canvas>.getImageData()` does all file-format decoding (PNG/JPEG/webcam frame) natively, so this crate never needs to exercise `image`'s PNG/JPEG *parsing* path in WASM — sidestepping any question of whether that codec chain (`png`, `zune-jpeg`, `flate2`) compiles cleanly to `wasm32-unknown-unknown` (it does, verified empirically — see `docs/MEMORY.md`).

**`web/`** (static site, no bundler): `index.html` (two tabs), `style.css`, `app.js` (vanilla ES modules). PNG export needed no Rust-side image encoding either — the frontend rasterizes the already-returned SVG via a `<canvas>` and uses the browser's native `canvas.toBlob('image/png')`.

## Files touched

- `Cargo.toml` (workspace), `Cargo.lock` (now committed), `.gitignore` (`web/pkg/`, `web/node_modules/`)
- `web/wasm-bindings/Cargo.toml`, `web/wasm-bindings/src/lib.rs` (new crate)
- `web/index.html`, `web/style.css`, `web/app.js`, `web/build.sh`, `web/README.md` (new)
- `web/package.json`, `web/package-lock.json`, `web/tests/smoke.mjs` (new — dev-only Playwright smoke test)
- `CLAUDE.md` (workspace/`Cargo.lock` convention note, module map entries, build command), `README.md` ("Try it in your browser" section), `.github/workflows/ci.yml` (new `web-ui` job)

## Verification

- `rustup target add wasm32-unknown-unknown` + `cargo install wasm-bindgen-cli --version 0.2.126 --locked` (pinned to match the `wasm-bindgen` crate version) → `web/build.sh` produces `web/pkg/` cleanly, no fallback needed (the `image`/`png`/`zune-jpeg`/`flate2` chain compiles to `wasm32-unknown-unknown` without issue).
- `cargo build --workspace`, `cargo test` (both feature configs), `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` (both configs) — all still green; the new workspace member didn't disturb the existing 60/47-test suite.
- `cargo clippy -p qrcode-wasm --target wasm32-unknown-unknown --all-targets -- -D warnings` clean.
- **Real in-browser round trip** (`web/tests/smoke.mjs`, Playwright + Chromium, committed as a dev-only test): loads the page, types text into the Encode tab, confirms an SVG renders with sane metadata, rasterizes that SVG to a PNG in-page, uploads it through the Decode tab's real file-input code path, and asserts the decoded text matches — all 5 assertions pass, zero console/page errors.
- Visually verified via screenshots: both tabs render correctly; fixed a layout bug during verification where the Decode tab inherited the Encode tab's 2-column grid and left a large empty gap (added a `.single-column` modifier).
