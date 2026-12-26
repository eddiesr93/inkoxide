#!/usr/bin/env bash
# Builds the Python package. With no argument, a wheel for this machine in target/wheels; with
# --develop, the package in packages/python/.venv, for its tests; with --assets, only the files it
# carries besides the engine. Further arguments go to maturin.
set -euo pipefail
cd "$(dirname "$0")/.."

maturin="maturin==1.16.0"
py=packages/python
assets=$py/src/inkoxide/assets
rm -rf "$assets"
mkdir -p "$assets/fonts" "$assets/hyphenation"
pnpm exec tsx scripts/python-assets.ts "$assets"
cp LICENSE "$py/LICENSE"

case "${1:-}" in
  --assets) ;;
  --develop)
    shift
    [[ -d $py/.venv ]] || uv venv --quiet --python ">=3.10" "$py/.venv"
    uv pip install --quiet --python "$py/.venv" "$maturin" pytest==9.2.0 pypdf==7.4.2 mypy==2.5.0 ruff==0.17.8
    (cd "$py" && VIRTUAL_ENV=$PWD/.venv .venv/bin/maturin develop --locked "$@")
    ;;
  *)
    [[ "$(uname -s)" == Darwin ]] && export CARGO_PROFILE_DIST_STRIP=false
    (cd "$py" && uvx --quiet "$maturin" build --profile dist --locked --out ../../target/wheels "$@")
    ;;
esac
