#!/bin/sh
# Builds the browser version into dist/ (or the folder given), ready for any
# static web server. Needs cargo with the wasm32-unknown-unknown target and
# python3; uses ffmpeg (much smaller sounds) and wasm-opt when installed.
set -eu
cd "$(dirname "$0")/.."
dist=${1:-dist}

# SIMD works in every browser with WebGL2 since 2023; the big stack is what
# the game has on the desktop
RUSTFLAGS="-C target-feature=+simd128,+bulk-memory,+nontrapping-fptoint,+sign-ext -C link-arg=-zstack-size=8388608" \
    cargo build --locked --profile web --target wasm32-unknown-unknown

wasm=${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/web/bosco-tech-fpv.wasm
if command -v wasm-opt >/dev/null; then
    wasm-opt -O3 --enable-simd --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals \
        "$wasm" -o "$wasm.opt" && wasm="$wasm.opt"
fi
python3 web/pack.py . "$wasm" "$dist"
