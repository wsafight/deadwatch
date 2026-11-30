#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

echo "==> 1. Checking Rust source file size limit (< 500 lines, tests excluded)"
# Test code doesn't count against the production-complexity budget: lines below
# the first `#[cfg(test)]` in each file are excluded. Files that are entirely
# test modules keep their full count.
OVER_LIMIT=""
while IFS= read -r -d '' file; do
    prod_lines="$(awk '/#\[cfg\(test\)\]/{exit} {count++} END {print count+0}' "$file")"
    if (( prod_lines > 500 )); then
        OVER_LIMIT+="$prod_lines $file"$'\n'
    fi
done < <(find apps crates -name '*.rs' -print0)
if [[ -n "$OVER_LIMIT" ]]; then
    echo "ERROR: Rust source files exceeding 500 production lines:"
    echo "$OVER_LIMIT"
    exit 1
fi
echo "OK: all Rust source files are <= 500 production lines."

echo "==> 2. Checking RON configs are single-sourced from assets/config"
if ls apps/deadwatch/src/game/defaults/*.ron >/dev/null 2>&1; then
    echo "ERROR: duplicate RON copies reintroduced under src/game/defaults/ — edit assets/config/ only"
    exit 1
fi
echo "OK: no duplicate RON copies; assets/config is the single source."

echo "==> 3. Checking crate layer boundaries"
bash checks/check-layers.sh

echo "==> 4. Running clippy across workspace (-D warnings)"
cargo clippy --workspace --all-targets -- -D warnings

echo "==> 5. Running workspace tests (default features — the shipped configuration)"
cargo test --workspace

echo "==> 6. Feature-matrix spot check: each opt-in feature compiles standalone"
# hot-reload and render-timing are never shipped together; --all-features would
# double the compile surface for a configuration nothing runs.
cargo check -p deadwatch --features hot-reload --quiet
cargo check -p deadwatch --features render-timing --quiet
echo "OK: opt-in features compile standalone."

echo "ALL CHECKS PASSED."
