#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

quick=0
echo "platform: $(uname -sm)"
[[ "${1:-}" == "--quick" ]] && quick=1

step() { printf '\n\033[1m== %s\033[0m\n' "$*"; }

step "rustfmt"
cargo fmt --all -- --check
cargo fmt --manifest-path fuzz/Cargo.toml -- --check

if [[ $quick == 0 ]]; then
  step "clippy"
  cargo clippy --workspace --all-targets --locked -- -D warnings
  cargo clippy --manifest-path fuzz/Cargo.toml --all-targets --locked -- -D warnings
fi

step "tests"
if [[ -z "${VERAPDF:-}" ]] && command -v verapdf >/dev/null; then
  export VERAPDF=verapdf
fi
[[ -n "${VERAPDF:-}" ]] || echo "verapdf not installed; PDF/A outputs not validated"
command -v qpdf >/dev/null || echo "qpdf not installed; fixture outputs not checked (apt install qpdf)"
command -v pdftotext >/dev/null ||
  echo "pdftotext not installed; extracted text not checked (apt install poppler-utils)"
cargo test --workspace --locked
cargo test --manifest-path fuzz/Cargo.toml --lib --locked

step "node binding (packages/inkoxide)"
if command -v node >/dev/null; then
  scripts/build-node.sh --debug >/dev/null
  if command -v pnpm >/dev/null; then pnpm install --frozen-lockfile --silent; fi
  log=$(mktemp)
  if (cd packages/inkoxide && node --test --test-reporter=tap test/*.test.js) >"$log" 2>&1; then
    grep -E '^# (pass|fail)' "$log"
  else
    cat "$log"
    exit 1
  fi
else
  echo "node not installed; skipped"
fi

step "WebAssembly (packages/wasm)"
cargo test -p inkoxide --no-default-features --features full --locked --test fixtures msgpack
cargo test -p inkoxide --no-default-features --features full --locked --test builtin_hyphenation
cargo test -p inkoxide --no-default-features --locked --test parts
if ! rustup target list --installed | grep -qx wasm32-unknown-unknown; then
  echo "the wasm32-unknown-unknown target is not installed; skipped (rustup target add wasm32-unknown-unknown)"
elif ! command -v pnpm >/dev/null; then
  echo "pnpm not installed; skipped"
else
  scripts/build-wasm.sh >/dev/null
  scripts/build-preview.sh >/dev/null
  node scripts/wasm-size.mjs
  log=$(mktemp)
  if (cd packages/wasm && INKOXIDE_BINDING=wasm node --test --test-reporter=tap ../inkoxide/test/*.test.js) >"$log" 2>&1; then
    grep -E '^# (pass|fail)' "$log"
  else
    cat "$log"
    exit 1
  fi
  node scripts/wasm-parity.mjs
  nightly=$(scripts/build-wasm.sh --toolchain)
  if ! rustup "+$nightly" component list --installed 2>/dev/null | grep -q '^rust-src'; then
    echo "$nightly with rust-src is not installed; the module with threads skipped" \
      "(rustup toolchain install $nightly --profile minimal --component rust-src)"
  else
    if ! out=$(scripts/build-wasm.sh --threads 2>&1); then
      echo "$out"
      exit 1
    fi
    node scripts/wasm-size.mjs | tail -1
    if (cd packages/wasm && INKOXIDE_BINDING=wasm-threads node --test --test-reporter=tap ../inkoxide/test/*.test.js test/*.test.js) >"$log" 2>&1; then
      grep -E '^# (pass|fail)' "$log"
    else
      cat "$log"
      exit 1
    fi
    node scripts/wasm-parity.mjs --threads
  fi
fi

step "TypeScript packages (typecheck, lint, tests)"
if command -v pnpm >/dev/null; then
  pnpm install --frozen-lockfile --silent
  pnpm typecheck
  pnpm lint
  pnpm format:check
  NODE_ENV=test pnpm test

  step "generated files up to date"
  scripts/check-generated.sh

  step "Python package (packages/python)"
  if command -v uv >/dev/null; then
    scripts/build-python.sh --develop >/dev/null
    scripts/test-python.sh
  else
    echo "uv not installed; skipped (https://docs.astral.sh/uv)"
  fi
else
  echo "pnpm not installed; skipped (npm i -g pnpm)"

  step "generated files up to date (those python3 writes; the others need pnpm)"
  scripts/check-generated.sh --python-only
fi

step "schema conformance of fixtures"
python3 scripts/check-schema.py

step "lockstep package versions"
python3 scripts/check-versions.py

if [[ $quick == 0 ]]; then
  step "cargo-deny"
  if command -v cargo-deny >/dev/null; then
    cargo deny check
  elif [[ -n "${CI:-}" ]]; then
    echo "cargo-deny not installed" >&2
    exit 1
  else
    echo "cargo-deny not installed; skipped (cargo install cargo-deny --locked)"
  fi

  step "fuzz smoke (30 s per target)"
  nightly=$(scripts/fuzz.sh --toolchain)
  host=$(rustc -vV | sed -n 's/^host: //p')
  if command -v cargo-fuzz >/dev/null &&
    rustup toolchain list | awk '{print $1}' | grep -qx -e "$nightly" -e "$nightly-$host"; then
    scripts/fuzz.sh 30
  else
    echo "$nightly or cargo-fuzz missing; skipped (see docs/TESTING.md)"
  fi

  if [[ -x scripts/visual-diff.sh ]]; then
    step "visual regression"
    scripts/visual-diff.sh
  fi
fi

step "all checks passed"
