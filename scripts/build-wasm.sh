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
elif [[ "${1:-}" == "--dist" || "${1:-}" == "--small" ]]; then
  kind=${1#--}
  out=packages/wasm/inkoxide.wasm
  # The engine for speed, and what it depends on for size.
  args=(--config 'profile.wasm.package.inkoxide.opt-level=2')
  if [[ $kind == small ]]; then
    out=packages/wasm/inkoxide-small.wasm
    args=(--no-default-features)
  fi
  CARGO_PROFILE_WASM_OPT_LEVEL=z \
    RUSTFLAGS="-Zunstable-options -Cpanic=immediate-abort -Zlocation-detail=none" \
    cargo "+$NIGHTLY" build -p inkoxide-wasm --target wasm32-unknown-unknown --profile wasm --locked \
    "${args[@]}" -Zbuild-std=panic_abort,std -Zbuild-std-features=optimize_for_size \
    --target-dir "target/wasm-$kind"
  cp "target/wasm-$kind/wasm32-unknown-unknown/wasm/inkoxide_wasm.wasm" "$out"
else
  cargo build -p inkoxide-wasm --target wasm32-unknown-unknown --profile wasm --locked
  out=packages/wasm/inkoxide.wasm
  cp target/wasm32-unknown-unknown/wasm/inkoxide_wasm.wasm "$out"
fi
rm -rf packages/wasm/hyphenation
cp -R crates/core/hyphenation packages/wasm/hyphenation
rm packages/wasm/hyphenation/README.md
echo "$out ($(wc -c <"$out" | tr -d ' ') bytes)"
