#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -q --profile dist -p inkoxide-cli
out=$(target/dist/inkoxide bench fixtures/docs/report-100p-realistic.json \
  --fonts fixtures/fonts --iterations 10 "$@")
median=$(sed -n 's/.*median \([0-9.]*\) ms.*/\1/p' <<<"$out")
[ -n "$median" ] || { echo "unexpected output: $out" >&2; exit 1; }
echo "$out" >&2
printf 'report-100p-realistic: median %.0f ms\n' "$median"
