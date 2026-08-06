#!/usr/bin/env bash
# Build the qrcode-wasm crate and generate its browser-ready JS glue into
# web/pkg/ (gitignored build output). Run from anywhere; paths are relative
# to this script's location.
#
# One-time setup:
#   rustup target add wasm32-unknown-unknown
#   cargo install wasm-bindgen-cli --version <matches the wasm-bindgen crate
#     version in web/wasm-bindings/Cargo.lock -- run `cargo install
#     wasm-bindgen-cli --version X.Y.Z --locked` with that version>
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

cargo build -p qrcode-wasm --target wasm32-unknown-unknown --release

mkdir -p web/pkg
wasm-bindgen target/wasm32-unknown-unknown/release/qrcode_wasm.wasm \
    --out-dir web/pkg \
    --target web \
    --no-typescript

echo "Built web/pkg/. Serve web/ with any static file server, e.g.:"
echo "  cd web && python3 -m http.server 8000"
