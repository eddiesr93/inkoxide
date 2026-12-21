#!/usr/bin/env bash
# Builds the WebAssembly module of @inkoxide/preview into packages/preview/src.
set -euo pipefail
cd "$(dirname "$0")/.."

RUSTFLAGS="-C target-feature=+simd128" cargo build -p inkoxide-preview \
  --target wasm32-unknown-unknown --profile wasm --locked --target-dir target/preview
out=packages/preview/src/inkoxide-preview.wasm
cp target/preview/wasm32-unknown-unknown/wasm/inkoxide_preview.wasm "$out"
echo "$out ($(wc -c <"$out" | tr -d ' ') bytes)"
