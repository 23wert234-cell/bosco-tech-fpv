#!/bin/sh
set -eu

INSTALL_DIR="${BOSCO_INSTALL_DIR:-$HOME/.local/share/bosco-tech-fpv}"
BIN_DIR="${BOSCO_BIN_DIR:-$HOME/.local/bin}"
APP_DIR="${BOSCO_APP_DIR:-$HOME/.local/share/applications}"

echo "Uninstalling Bosco Tech FPV..."

rm -f "$BIN_DIR/bosco-tech-fpv"
rm -f "$APP_DIR/bosco-tech-fpv.desktop" "$APP_DIR/bosco-tech-fpv-update.desktop"
rm -rf "$INSTALL_DIR"

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi

echo "Bosco Tech FPV has been uninstalled."
