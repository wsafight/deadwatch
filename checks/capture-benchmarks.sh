#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 1 || -z "$1" ]]; then
  echo "Usage: bash checks/capture-benchmarks.sh <stable-machine-label>" >&2
  exit 2
fi
cd "$(dirname "${BASH_SOURCE[0]}")/.."
capture_directory="$(mktemp -d "${TMPDIR:-/tmp}/deadwatch-captures.XXXXXX")"
echo "Capture directory: $capture_directory"
cargo build --locked --release -p deadwatch --target-dir target
for scenario in low medium high skills-low skills-medium skills-high; do
  echo "Capturing $scenario"
  target/release/deadwatch --benchmark "$scenario" \
    --perf-machine "$1" --perf-report "$capture_directory/$scenario.csv"
done
echo "Captures collected in $capture_directory; no performance thresholds were applied."
