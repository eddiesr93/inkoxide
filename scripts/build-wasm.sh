#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

NIGHTLY=nightly-2026-07-09
if [[ "${1:-}" == "--toolchain" ]]; then
  echo "$NIGHTLY"
  exit 0
fi

if [[ "${1:-}" == "--threads" ]]; then
  RUSTFLAGS="-C target-feature=+atomics,+bulk-memory" cargo "+$NIGHTLY" build -p inkoxide-wasm \
    --target wasm32-unknown-unknown --profile wasm --locked --features threads \
    -Zbuild-std=panic_abort,std --target-dir target/wasm-threads
  out=packages/wasm/inkoxide-threads.wasm
  cp target/wasm-threads/wasm32-unknown-unknown/wasm/inkoxide_wasm.wasm "$out"
else
  cargo build -p inkoxide-wasm --target wasm32-unknown-unknown --profile wasm --locked
  out=packages/wasm/inkoxide.wasm
  cp target/wasm32-unknown-unknown/wasm/inkoxide_wasm.wasm "$out"
fi
rm -rf packages/wasm/hyphenation
cp -R crates/core/hyphenation packages/wasm/hyphenation
rm packages/wasm/hyphenation/README.md
echo "$out ($(wc -c <"$out" | tr -d ' ') bytes)"
