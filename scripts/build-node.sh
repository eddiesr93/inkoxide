#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

profile=release
[[ "${1:-}" == "--debug" ]] && profile=debug
if [[ $profile == release ]]; then
  cargo build -p inkoxide-node --release
else
  cargo build -p inkoxide-node
fi

triple=$(node scripts/platforms.mjs --host)
case "$(uname -s)" in
  Darwin) lib=libinkoxide_node.dylib ;;
  MINGW*|MSYS*|CYGWIN*) lib=inkoxide_node.dll ;;
  *) lib=libinkoxide_node.so ;;
esac
cp "target/$profile/$lib" "packages/inkoxide/inkoxide.$triple.node"
echo "packages/inkoxide/inkoxide.$triple.node"

packed=$(cd packages/inkoxide && npm pack --dry-run --json 2>/dev/null)
for f in index.js index.d.ts README.md package.json "inkoxide.$triple.node"; do
  grep -q "\"path\": \"$f\"" <<<"$packed" || { echo "packages/inkoxide is missing $f" >&2; exit 1; }
done
