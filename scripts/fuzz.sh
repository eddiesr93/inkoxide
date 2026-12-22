#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../fuzz"

all=(render_tree render_json render_svg render_svg_tree embed_pdf register_font)
if [[ "${1:-}" == "--list" ]]; then
  printf '%s\n' "${all[@]}"
  exit 0
fi
toolchain="${FUZZ_TOOLCHAIN:-nightly-2026-10-11}"
if [[ "${1:-}" == "--toolchain" ]]; then
  echo "$toolchain"
  exit 0
fi

secs="${1:-60}"
shift || true
targets=("$@")
if [[ ${#targets[@]} -eq 0 ]]; then
  targets=("${all[@]}")
fi
limits=(-timeout=10 -rss_limit_mb=2048)
malloc=GLIBC_TUNABLES=glibc.malloc.mmap_threshold=131072
documents=(-timeout=30 -report_slow_units=30)
fuzz=(cargo "+$toolchain" fuzz)
build=(-O --sanitizer none)

flags() {
  mkdir -p "corpus/$1"
  case $1 in
    render_tree)
      echo -fork=3 -ignore_crashes=1 -ignore_timeouts=1 -ignore_ooms=1 -max_len=8192 "${documents[@]}" ;;
    render_json)
      cp ../fixtures/docs/*.json corpus/render_json/
      echo -dict=render_json.dict "${documents[@]}" ;;
    render_svg)
      cp ../fixtures/images/* corpus/render_svg/
      echo -dict=render_svg.dict ;;
    render_svg_tree)
      echo -fork=2 -ignore_crashes=1 -ignore_timeouts=1 -ignore_ooms=1 -max_len=4096 ;;
    embed_pdf)
      cp ../fixtures/images/*.pdf corpus/embed_pdf/
      echo -max_len=65536 "${documents[@]}" ;;
    register_font)
      cp ../fixtures/fonts/*.ttf ../fixtures/fonts/*.otf ../fixtures/fonts/woff/* \
        ../fixtures/fonts/malformed/* ../fixtures/fonts/limits/* corpus/register_font/
      echo -max_len=1048576 ;;
    *)
      echo "unknown fuzz target: $1" >&2
      return 1 ;;
  esac
}

mkdir -p logs artifacts
for t in "${targets[@]}"; do
  "${fuzz[@]}" build "${build[@]}" "$t" >/dev/null 2>&1 || "${fuzz[@]}" build "${build[@]}" "$t" || {
    echo "fuzz: $t does not build" >&2
    exit 2
  }
done

before=$(find artifacts -type f | wc -l)
pids=()
for t in "${targets[@]}"; do
  read -ra args <<<"$(flags "$t")"
  env "$malloc" "${fuzz[@]}" run "${build[@]}" "$t" -- "${limits[@]}" -max_total_time="$secs" \
    "${args[@]}" >"logs/$t.log" 2>&1 &
  pids+=($!)
done
status=0
for pid in "${pids[@]}"; do
  wait "$pid" || status=1
done
after=$(find artifacts -type f | wc -l)

stats() {
  grep -a -E '^#[0-9]+' "logs/$1.log" | tail -1 | sed 's/ MS: .*//' |
    grep -a -o -E '^#[0-9]+| (cov|ft|corp|lim|exec/s|rss|oom/timeout/crash|time|job): [0-9/]+(Kb|Mb|s)?' |
    sed 's/^ //' | paste -sd ' ' - || true
}
for t in "${targets[@]}"; do
  echo "$t: $(stats "$t")"
done
if [[ $after -gt $before || $status -ne 0 ]]; then
  echo "fuzz findings: $((after - before)) new in fuzz/artifacts (details in fuzz/logs)"
  exit 1
fi
echo "fuzz: no findings in ${secs}s per target"
