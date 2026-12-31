#!/bin/sh
# Pack target/release/bosco-tech-fpv into dist/Bosco-Tech-FPV-x86_64.AppImage.
# Run `cargo build --release` first. Needs curl, file and sha256sum.
set -eu
cd "$(dirname "$0")/../.."
OUT=dist/Bosco-Tech-FPV-x86_64.AppImage
WORK=target/appimage
DIR="$WORK/AppDir"

fetch() { # url sha256 file
    [ -f "$3" ] || curl -fsSL --retry 3 -o "$3" "$1"
    echo "$2  $3" | sha256sum -c -
}

rm -rf "$DIR"
mkdir -p dist "$DIR/usr/bin" "$DIR/usr/share/bosco-tech-fpv"
fetch https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage \
    ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0 "$WORK/appimagetool"
fetch https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64 \
    2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d "$WORK/runtime"
chmod +x "$WORK/appimagetool"

install -m755 target/release/bosco-tech-fpv "$DIR/usr/bin/"
share="$DIR/usr/share/bosco-tech-fpv"
mkdir -p "$share"
# all of it, so that a new folder can't be forgotten
cp -r assets data docs/ASSETS.md docs/PLACES.md "$DIR/usr/share/bosco-tech-fpv/"
rm -rf "$DIR/usr/share/bosco-tech-fpv/data/photos"
# they are inside the program (src/airframe.rs)
rm -rf "$DIR/usr/share/bosco-tech-fpv/assets/models"
install -m755 packaging/appimage/AppRun "$DIR/AppRun"
install -m644 packaging/appimage/bosco-tech-fpv.desktop "$DIR/"
install -m644 assets/logo.svg "$DIR/bosco-tech-fpv.svg"

# extract-and-run: CI containers have no FUSE
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$WORK/appimagetool" \
    --runtime-file "$WORK/runtime" "$DIR" "$OUT"
echo "built $OUT"
