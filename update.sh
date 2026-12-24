#!/bin/sh
# Update BOSCO TECH FPV: pull the newest code, compile it (many minutes), and
# start it. HOME > UPDATE in the game does it without compiling.
# Your options.json / controller.json live next to the game and are kept.
set -e
cd "$(dirname "$0")"
git pull --ff-only
test -s assets/audio/music_menu.wav && test -s docs/ASSETS.md || exit 1
cargo build --release
./target/release/bosco-tech-fpv