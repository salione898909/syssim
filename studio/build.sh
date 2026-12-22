#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
cargo build --locked --release -p syssim-wasm --target wasm32-unknown-unknown
wasm-bindgen --target no-modules --out-dir studio/pkg --out-name engine target/wasm32-unknown-unknown/release/syssim_wasm.wasm
python3 studio/bundle.py
