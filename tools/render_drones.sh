#!/bin/sh
# Renders every aircraft to docs/drones/*.jpg without a display or a GPU.
# Usage: tools/render_drones.sh [output directory]   (needs Xvfb and Mesa)
set -e
cd "$(dirname "$0")/.."
out=$(mkdir -p "${1:-docs/drones}" && cd "${1:-docs/drones}" && pwd)
bin=${BIN:-target/release/bosco-tech-fpv}
[ -x "$bin" ] || cargo build --release
# the first free display number
n=90
while [ -e "/tmp/.X11-unix/X$n" ]; do n=$((n + 1)); done
Xvfb ":$n" -screen 0 1280x720x24 +extension GLX >/dev/null 2>&1 &
xvfb=$!
trap 'kill $xvfb 2>/dev/null' EXIT
sleep 2
DISPLAY=":$n" LIBGL_ALWAYS_SOFTWARE=1 BOSCO_NOVSYNC=1 BOSCO_RENDER_DRONES="$out" "$bin"
ls -l "$out"
