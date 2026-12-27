#!/bin/sh
set -eu

INSTALL_DIR="${BOSCO_INSTALL_DIR:-$HOME/.local/share/bosco-tech-fpv}"
BIN_DIR="${BOSCO_BIN_DIR:-$HOME/.local/bin}"
APP_DIR="${BOSCO_APP_DIR:-$HOME/.local/share/applications}"

# tells install.sh that only the player's files are left in the folder
MARK=.kept-by-uninstall

usage() {
    cat <<EOF
Usage: uninstall.sh [--keep-saves | --delete-saves]

Removes Bosco Tech FPV from $INSTALL_DIR.
Your own files there (options, records, ghosts, profile, own maps, photos and
videos) are kept unless you say otherwise. A later install finds them again.

  --keep-saves     keep them without asking
  --delete-saves   delete them without asking
  -h, --help       show this text

Without either you are asked. Where nobody can answer (no terminal) they are
kept.
EOF
}

saves=ask
for a in "$@"; do
    case "$a" in
        --keep-saves) saves=keep ;;
        --delete-saves) saves=delete ;;
        -h | --help) usage; exit 0 ;;
        *) printf 'Unknown option: %s\n\n' "$a" >&2; usage >&2; exit 2 ;;
    esac
done

# What is there besides the program: all that is not part of the repository
# and was not built. (Saves beside the binary count too, the game looks there.)
if [ -e "$INSTALL_DIR/.git" ] && git -C "$INSTALL_DIR" rev-parse HEAD >/dev/null 2>&1; then
    repo=1
else
    repo=
fi
built() {
    find "$INSTALL_DIR/target/release" -maxdepth 1 \
        \( -name '*.json' ! -name update-state.json -o -name '*.json.bad' -o -name custom_maps -o -name exported_maps -o -name data \) 2>/dev/null || true
}
own() {
    git -C "$INSTALL_DIR" ls-files --others --directory --no-empty-directory -- . ':!/target' ':!/update-state.json'
    built | while IFS= read -r f; do printf '%s\n' "${f#"$INSTALL_DIR/"}"; done
}
if [ ! -d "$INSTALL_DIR" ]; then
    left=
elif [ "$repo" ]; then
    left="$(own)"
else
    # nothing tells here what belongs to the player
    left="$(ls -A "$INSTALL_DIR" | grep -vx "$MARK" || true)"
fi

if [ "$left" ] && [ "$saves" = ask ]; then
    saves=keep
    if [ -t 0 ]; then
        printf 'These files in %s are yours:\n' "$INSTALL_DIR"
        printf '%s\n' "$left" | head -n 20 | sed 's/^/    /'
        [ "$(printf '%s\n' "$left" | wc -l)" -le 20 ] || echo "    ..."
        printf 'Delete them too? [y/N]: '
        read -r ans || ans=n
        case "$ans" in
            [yY] | [yY][eE][sS]) saves=delete ;;
        esac
    fi
fi

echo "Uninstalling Bosco Tech FPV..."

rm -f "$BIN_DIR/bosco-tech-fpv"
rm -f "$APP_DIR/bosco-tech-fpv.desktop" "$APP_DIR/bosco-tech-fpv-update.desktop"
if [ -z "$left" ] || [ "$saves" = delete ]; then
    rm -rf "$INSTALL_DIR"
elif [ "$repo" ]; then
    git -C "$INSTALL_DIR" ls-files -z | (cd "$INSTALL_DIR" && xargs -0 rm -f --)
    if [ "$(built)" ]; then
        # what was built, but not the player's files beside it
        find "$INSTALL_DIR/target" -mindepth 1 -maxdepth 1 ! -name release -exec rm -rf {} +
        find "$INSTALL_DIR/target/release" -mindepth 1 -maxdepth 1 \
            ! \( -name '*.json' ! -name update-state.json -o -name '*.json.bad' -o -name custom_maps -o -name exported_maps -o -name data \) -exec rm -rf {} +
    else
        rm -rf "$INSTALL_DIR/target"
    fi
    rm -rf "$INSTALL_DIR/.git" "$INSTALL_DIR/update-state.json"
    find "$INSTALL_DIR" -mindepth 1 -type d -empty -delete
    : >"$INSTALL_DIR/$MARK"
fi

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi

echo "Bosco Tech FPV has been uninstalled."
if [ -d "$INSTALL_DIR" ]; then
    echo "Your options, records, ghosts, profile and maps are kept in"
    echo "    $INSTALL_DIR"
    if [ ! -e "$INSTALL_DIR/$MARK" ]; then
        echo "with the rest of that folder: it is no git checkout, so the program could not be told from your files."
    fi
fi
