#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

echo "==> 1. Checking Rust source file size limit (< 500 lines)"
OVER_LIMIT="$(find apps crates -name '*.rs' -print0 | xargs -0 wc -l | awk '$2 != "total" && $1 > 500 {print}')"
if [[ -n "$OVER_LIMIT" ]]; then
    echo "ERROR: Rust source files exceeding 500 lines:"
    echo "$OVER_LIMIT"
    exit 1
fi
echo "OK: all Rust source files are <= 500 lines."

echo "==> 2. Checking embedded fallback RON configs match assets/config"
for cfg in gameplay.ron weapons.ron framework.ron; do
    if ! diff -q "apps/deadwatch/assets/config/$cfg" "apps/deadwatch/src/game/defaults/$cfg" >/dev/null; then
        echo "ERROR: config drift detected between assets/config/$cfg and src/game/defaults/$cfg"
        exit 1
    fi
done
echo "OK: all RON defaults are in sync."

echo "==> 3. Checking crate layer boundaries"
bash checks/check-layers.sh

echo "==> 4. Running clippy across workspace (-D warnings)"
cargo clippy --workspace --all-targets -- -D warnings

echo "==> 5. Running workspace tests with all crate features enabled"
cargo test --workspace --all-features

echo "ALL CHECKS PASSED."
