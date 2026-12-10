#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo test -q -p inkoxide --test fixtures
python3 scripts/visual-diff.py --update
