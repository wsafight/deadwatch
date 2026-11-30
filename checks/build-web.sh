#!/usr/bin/env bash
# Build, optimize, compress, and package the deadwatch wasm web release.
#
# Usage: bash checks/build-web.sh [--skip-build]
#
# Pipeline: trunk build (wasm-release profile) -> wasm-opt -Oz (if available)
# -> gzip + brotli precompression -> copy into package/deadwatch-web -> zip.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APP="$ROOT/apps/deadwatch"
DIST="$APP/dist"
OUT="$ROOT/package/deadwatch-web"
ZIP="$ROOT/package/deadwatch-web-release.zip"

SKIP_BUILD=0
for arg in "$@"; do
    case "$arg" in
        --skip-build) SKIP_BUILD=1 ;;
        *) echo "unknown argument: $arg" >&2; exit 2 ;;
    esac
done

if [[ "$SKIP_BUILD" -eq 0 ]]; then
    echo "==> trunk build (wasm-release profile)"
    (cd "$APP" && trunk build --release --cargo-profile wasm-release)
else
    echo "==> skipping trunk build (--skip-build)"
fi

WASM="$(ls "$DIST"/deadwatch-*_bg.wasm 2>/dev/null | head -1 || true)"
if [[ -z "$WASM" ]]; then
    echo "ERROR: no deadwatch-*_bg.wasm in $DIST — build first." >&2
    exit 1
fi
JS="${WASM%_bg.wasm}.js"
BEFORE="$(stat -f%z "$WASM")"
echo "==> wasm before optimization: $((BEFORE / 1024 / 1024)) MiB"

# wasm-opt: trunk only optimizes when the binary is resolvable; a missing
# binary silently ships a multi-hundred-MiB artifact, so do it explicitly.
if command -v wasm-opt >/dev/null 2>&1; then
    echo "==> wasm-opt -Oz"
    wasm-opt -Oz \
        --enable-bulk-memory --enable-bulk-memory-opt \
        --enable-nontrapping-float-to-int --enable-sign-ext \
        --enable-mutable-globals \
        "$WASM" -o "$WASM.opt"
    mv "$WASM.opt" "$WASM"
    AFTER="$(stat -f%z "$WASM")"
    echo "==> wasm after wasm-opt: $((AFTER / 1024 / 1024)) MiB ($((100 * AFTER / BEFORE))% of original)"
else
    echo "WARNING: wasm-opt not found — shipping unoptimized wasm." >&2
    echo "         install binaryen (brew install binaryen) for ~60% smaller output." >&2
fi

echo "==> staging into $OUT"
rm -rf "$OUT"
mkdir -p "$OUT"
cp -R "$DIST"/. "$OUT/"

echo "==> precompressing (gzip + brotli where available)"
find "$OUT" -type f \( -name '*.wasm' -o -name '*.js' -o -name '*.html' \) | while read -r f; do
    gzip -9 -k -f "$f"
    if command -v brotli >/dev/null 2>&1; then
        brotli -q 11 -k -f "$f"
    fi
done
if ! command -v brotli >/dev/null 2>&1; then
    echo "WARNING: brotli not found — gzip only. install brotli for smaller precompressed assets." >&2
fi

echo "==> sizes"
ls -lh "$OUT"/deadwatch-*_bg.wasm* 2>/dev/null | awk '{print "    " $5 "  " $9}'

echo "==> zip archive"
rm -f "$ZIP"
(cd "$OUT" && zip -q -r "$ZIP" . -x '*.gz' -x '*.br')
echo "==> wrote $ZIP ($(du -h "$ZIP" | awk '{print $1}'))"
echo "DONE."
