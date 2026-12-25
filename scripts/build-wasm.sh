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
elif [[ "${1:-}" == "--small" ]]; then
  CARGO_PROFILE_WASM_OPT_LEVEL=z \
    RUSTFLAGS="-Zunstable-options -Cpanic=immediate-abort -Zlocation-detail=none" \
    cargo "+$NIGHTLY" build -p inkoxide-wasm --target wasm32-unknown-unknown --profile wasm --locked \
    --no-default-features -Zbuild-std=panic_abort,std -Zbuild-std-features=optimize_for_size \
    --target-dir target/wasm-small
  out=packages/wasm/inkoxide-small.wasm
  cp target/wasm-small/wasm32-unknown-unknown/wasm/inkoxide_wasm.wasm "$out"
else
  cargo build -p inkoxide-wasm --target wasm32-unknown-unknown --profile wasm --locked
  out=packages/wasm/inkoxide.wasm
  cp target/wasm32-unknown-unknown/wasm/inkoxide_wasm.wasm "$out"
fi
rm -rf packages/wasm/hyphenation
cp -R crates/core/hyphenation packages/wasm/hyphenation
rm packages/wasm/hyphenation/README.md
echo "$out ($(wc -c <"$out" | tr -d ' ') bytes)"
