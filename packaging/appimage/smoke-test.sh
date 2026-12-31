#!/bin/sh
# Start the AppImage on a virtual display with software OpenGL and check that
# it loads its files and is still drawing after a while.
set -eu
APP="$(readlink -f "$1")"
export BOSCO_SAVE_DIR="$(mktemp -d)" APPIMAGE_EXTRACT_AND_RUN=1 LIBGL_ALWAYS_SOFTWARE=1
export BOSCO_NOVSYNC=1 BOSCO_NOMENU=1 BOSCO_AUTOSTART=1 BOSCO_STATS=1
LOG="$BOSCO_SAVE_DIR/log.txt"
status=0
timeout 120 xvfb-run -a -s "-screen 0 1280x720x24 +extension GLX" "$APP" >"$LOG" 2>&1 || status=$?
frames=$(grep -c '^stats frame' "$LOG" || true)
echo "exit $status after $frames frames"
# 124: timeout had to stop it, so it neither crashed nor quit
if [ "$status" -ne 124 ] || [ "$frames" -lt 5 ]; then
    grep -v '^stats frame' "$LOG" | tail -40
    exit 1
fi
# every shader of every map and LIGHTING step has to compile and link
status=0
BOSCO_SHADER_CHECK=1 timeout 1200 xvfb-run -a -s "-screen 0 1280x720x24 +extension GLX" "$APP" >"$LOG.shaders" 2>&1 || status=$?
grep '^shaders:' "$LOG.shaders" || true
if [ "$status" -ne 0 ]; then
    tail -40 "$LOG.shaders"
    exit 1
fi
if grep 'look: no prop' "$LOG" | sort -u | grep .; then
    echo "files are missing in the package"
    exit 1
fi
