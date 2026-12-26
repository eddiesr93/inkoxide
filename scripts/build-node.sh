#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

case "${1:-}" in
  --debug) profile=debug cargo=() ;;
  --dist) profile=dist cargo=(--profile dist) ;;
  *) profile=release cargo=(--release) ;;
esac
[[ "$(uname -s)" == Darwin ]] && export CARGO_PROFILE_DIST_STRIP=false
cargo build -p inkoxide-node ${cargo[@]+"${cargo[@]}"}

triple=$(node scripts/platforms.mjs --host)
case "$(uname -s)" in
  Darwin) lib=libinkoxide_node.dylib ;;
  MINGW*|MSYS*|CYGWIN*) lib=inkoxide_node.dll ;;
  *) lib=libinkoxide_node.so ;;
esac
cp "target/$profile/$lib" "packages/inkoxide/inkoxide.$triple.node"
if [[ $profile == dist && "$(uname -s)" == Darwin ]]; then
  strip -x "packages/inkoxide/inkoxide.$triple.node"
  codesign --force --sign - "packages/inkoxide/inkoxide.$triple.node"
fi
echo "packages/inkoxide/inkoxide.$triple.node"

packed=$(cd packages/inkoxide && npm pack --dry-run --json 2>/dev/null)
for f in index.js index.d.ts README.md package.json "inkoxide.$triple.node"; do
  grep -q "\"path\": \"$f\"" <<<"$packed" || { echo "packages/inkoxide is missing $f" >&2; exit 1; }
done
