#!/usr/bin/env bash
# Checks the performance targets in docs/architecture.md § Performance targets:
# startup under 50 ms, and at least 1 MB of prose per second (spelling off).
# Timing depends on the machine, so this isn't part of tools/check.sh. Exits 1 on a miss.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo build --release --quiet
bin=target/release/gramblit
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export XDG_CONFIG_HOME="$tmp/xdg"

# The best of five runs, in milliseconds.
best_ms() {
  local best=999999
  for _ in 1 2 3 4 5; do
    local s e ms
    s=$(date +%s%N)
    "$@" >/dev/null 2>&1 || true
    e=$(date +%s%N)
    ms=$(( (e - s) / 1000000 ))
    (( ms < best )) && best=$ms
  done
  echo "$best"
}

# 1 MB of prose: the project's own docs, repeated.
while [ "$(stat -c %s "$tmp/prose.txt" 2>/dev/null || echo 0)" -lt 1000000 ]; do
  cat docs/*.md >> "$tmp/prose.txt"
done
head -c 1000000 "$tmp/prose.txt" > "$tmp/1mb.txt"
cp "$tmp/1mb.txt" "$tmp/1mb.md"

fail=0
check() { # name, ms, limit
  if (( $2 <= $3 )); then echo "ok    $1: $2 ms (limit $3 ms)"; else echo "SLOW  $1: $2 ms (limit $3 ms)"; fail=1; fi
}
check "startup" "$(best_ms "$bin" --spell-backend none - </dev/null)" 50
check "1 MB text" "$(best_ms "$bin" --spell-backend none -q "$tmp/1mb.txt")" 1000
check "1 MB markdown" "$(best_ms "$bin" --spell-backend none -q "$tmp/1mb.md")" 1000
check "1 MB text, strict" "$(best_ms "$bin" --spell-backend none -q -p strict "$tmp/1mb.txt")" 1000
exit $fail
