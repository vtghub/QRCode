# QRCode

A spec-complete QR Code (ISO/IEC 18004) encoder **and** decoder, written from scratch in Rust — including decoding real photos (rotation, perspective skew, and noise), not just reading back a symbol's own output.

## Why this exists

Most from-scratch or toy QR implementations cut the same corners:

- **Everything goes out as byte mode**, even long runs of digits or uppercase text that numeric/alphanumeric mode would pack far more densely.
- **The mask pattern is hardcoded** (usually mask 0) instead of actually trying all 8 candidates against the spec's penalty rules and picking the best.
- **Error correction is weak or absent on the decode side** — encoding includes Reed–Solomon parity, but decoding never uses it to *correct* damaged data, only to detect it (or doesn't check it at all).
- **Decoding only ever reads back the encoder's own clean output**, never a real image with rotation, perspective distortion, or noise.

This crate is built to avoid all four:

1. **Optimal segmentation** — a dynamic program (`src/segment.rs`) finds the true minimum-bit-cost split of the input into numeric/alphanumeric/byte/Kanji segments, correctly accounting for the fact that the marginal cost of the next character depends on where it falls within its mode's packing group (digits: 3-per-10-bits; alphanumeric: 2-per-11-bits).
2. **Real mask selection** — all 8 mask patterns are tried against the spec's 4 penalty rules (`src/mask.rs`), and the true minimum is used.
3. **Real Reed–Solomon correction** — GF(256) syndromes → Berlekamp–Massey → Chien search → Forney algorithm (`src/reed_solomon.rs`), correcting up to the block's actual EC capacity and never silently accepting an over-limit "correction."
4. **Image decoding, not just bitmap decoding** — `decode_image` binarizes a real image, locates the 3 finder patterns via the spec's own 1:1:3:1:1 ratio scan, fits a genuine projective transform (using the alignment pattern as a 4th correspondence point on versions ≥2), and samples the module grid — recovering data from rotated and perspective-skewed renders, not just a clean re-read of its own output.

## Architecture

- **Encode path**: `segment.rs` (optimal DP) → `encoder.rs` (bitstream, version auto-selection, RS blocks, interleaving) → `matrix.rs` (function patterns + data placement) → `mask.rs` (best-of-8 mask selection) → `qrcode.rs`'s `QrCode`.
- **Decode path**: `decode::decode_matrix` (the fast path — an already-known-good grid) and, behind the `image-io` feature, `decode::decode_image`/`decode_file`/`decode_bytes` (`decode/binarize.rs` → `decode/finder.rs` → `decode/perspective.rs` + `decode/alignment.rs` → `decode/mod.rs`'s sampling → `decode_matrix`).
- **Shared invariant**: `matrix.rs`'s `data_module_positions` is the *only* place the zigzag data-placement order is defined, used identically by both the encoder's writer and the decoder's reader.

See `CLAUDE.md` for the full module map, documented known limitations, and build/test conventions.

## Installation

```toml
[dependencies]
qrcode = { git = "https://github.com/vtghub/QRCode" }
```

By default this pulls in the `image` crate (PNG/JPEG I/O and photo decoding). If you only need the zero-dependency matrix/SVG output and `decode_matrix`, disable it:

```toml
qrcode = { git = "https://github.com/vtghub/QRCode", default-features = false }
```

## Usage

### Encode

```rust
use qrcode::{QrCode, EcLevel};

let qr = QrCode::encode(b"https://example.com", EcLevel::Medium)?;
println!("version {}, {}x{} modules", qr.version().value(), qr.size(), qr.size());

// Zero-dependency raw matrix.
let matrix: Vec<Vec<bool>> = qr.to_matrix(); // true = dark module

// SVG (no dependency).
let svg = qrcode::render::svg::to_svg(&qr, /* module_size */ 8, /* quiet_zone */ 4);

// PNG (requires the default `image-io` feature).
qrcode::render::raster::save_png(&qr, 8, 4, "out.png")?;
```

### Decode

```rust
use qrcode::decode_matrix;

// From a matrix you already have (e.g. round-tripping your own output).
let decoded = decode_matrix(&qr.to_matrix())?;
assert_eq!(decoded.data, b"https://example.com");

// From a real image (requires the default `image-io` feature).
let decoded = qrcode::decode::decode_file("photo.jpg")?;
println!("{}", String::from_utf8_lossy(&decoded.data));
```

### Command-line examples

```bash
cargo run --example encode -- "https://example.com" out.png
cargo run --example decode -- out.png
```

### Try it in your browser

`web/` is a static, no-backend interactive test page — type text and watch
a real QR code render live, or decode one from an uploaded image or your
webcam. It runs the actual crate compiled to WebAssembly (no reimplemented
logic in JS):

```bash
web/build.sh
cd web && python3 -m http.server 8000   # or any static file server
```

Then open `http://localhost:8000`. See `web/README.md` for details,
including an automated Playwright smoke test that drives a real browser
through an encode → render → decode round trip.

## Testing

```bash
cargo test                        # full test suite
cargo test --no-default-features  # matrix/SVG encode + decode_matrix only, no `image` dependency
```

The suite includes: exact validation against ISO/IEC 18004 Annex I's published worked example, brute-force cross-checks of the segmentation DP against exhaustive short strings, full encode→decode round trips across all 40 versions × 4 EC levels, Reed–Solomon correction up to (and rejection beyond) each block's error-correction capacity, and image decoding under synthetic rotation and perspective skew.
