#!/usr/bin/env bash
# Lints, typechecks and tests the Python package that scripts/build-python.sh --develop built.
set -euo pipefail
cd "$(dirname "$0")/../packages/python"
bin=$PWD/.venv/bin
"$bin/ruff" check --quiet .
"$bin/ruff" format --quiet --check .
"$bin/mypy" --strict src
"$bin/python" -m pytest -q
