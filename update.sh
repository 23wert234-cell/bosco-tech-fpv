#!/bin/sh
# Update BOSCO TECH FPV: pull the newest code, rebuild, and start it.
# Your options.json / controller.json live next to the game and are kept.
set -e
cd "$(dirname "$0")"
git pull --ff-only
cargo build --release
./target/release/bosco-tech-fpv