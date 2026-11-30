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

echo "==> 2. Checking crate layer boundaries"
bash checks/check-layers.sh

echo "==> 3. Running clippy across workspace"
cargo clippy --workspace --all-targets

echo "==> 4. Running workspace tests with all crate features enabled"
cargo test --workspace --all-features

echo "ALL CHECKS PASSED."
