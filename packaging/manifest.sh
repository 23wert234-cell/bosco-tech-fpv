#!/bin/sh
# Write dist/update.json, by which the game finds and checks its updates
# (src/update.rs), and put the plain binary next to it. Run `cargo build
# --release` and packaging/appimage/build.sh first. Needs jq and sha256sum.
# The titles of the changes come out of the binary and stay JSON all the way;
# no shell ever sees them as code.
set -eu
cd "$(dirname "$0")/.."
BINARY=bosco-tech-fpv-linux-x86_64
APPIMAGE=Bosco-Tech-FPV-x86_64.AppImage

cp target/release/bosco-tech-fpv "dist/$BINARY"
"dist/$BINARY" --build-info >dist/build-info.json

# the binary has to know its commit, and it has to be this one
head="$(git rev-parse HEAD)"
jq -e --arg head "$head" '.commit == $head' dist/build-info.json >/dev/null || {
    echo "the binary is not a build of $head" >&2
    exit 1
}

entry() { # file
    sum="$(sha256sum "dist/$1")"
    jq -n --arg name "$1" --argjson size "$(stat -c %s "dist/$1")" --arg sha256 "${sum%% *}" '$ARGS.named'
}
entry "$APPIMAGE" >dist/files.json
entry "$BINARY" >>dist/files.json
jq --slurpfile files dist/files.json '. + {files: $files}' dist/build-info.json >dist/update.json
rm dist/build-info.json dist/files.json
jq 'del(.changes)' dist/update.json
