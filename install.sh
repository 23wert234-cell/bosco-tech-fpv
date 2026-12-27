#!/usr/bin/env sh
set -eu

REPO_URL="https://github.com/23wert234-cell/bosco-tech-fpv.git"
INSTALL_DIR="${BOSCO_INSTALL_DIR:-$HOME/.local/share/bosco-tech-fpv}"
BIN_DIR="$HOME/.local/bin"
APP_DIR="$HOME/.local/share/applications"

log() { printf '\n==> %s\n' "$1"; }
err() { printf 'ERROR: %s\n' "$1" >&2; exit 1; }

run_root() {
    if [ "$(id -u)" -eq 0 ]; then
        "$@"
    elif command -v sudo >/dev/null 2>&1; then
        sudo "$@"
    else
        su -c "$*"
    fi
}

log "Installing system dependencies..."
if command -v pacman >/dev/null 2>&1; then
    # Arch does not install rustup beside its own rust package; what to do with
    # that one is asked below
    rustup=rustup
    if pacman -Qq rust >/dev/null 2>&1; then rustup=; fi
    # shellcheck disable=SC2086
    run_root pacman -S --needed --noconfirm \
        git curl base-devel $rustup alsa-lib libx11 mesa libxkbcommon \
        libxi libxcursor libxinerama libxrandr libxss
elif command -v apt-get >/dev/null 2>&1; then
    run_root apt-get update
    run_root apt-get install -y \
        git curl build-essential pkg-config libasound2-dev \
        libxkbcommon0 libxi6 libxcursor1 libxinerama1 libxrandr2 libxss1
elif command -v dnf >/dev/null 2>&1; then
    run_root dnf install -y \
        git curl gcc gcc-c++ make alsa-lib-devel \
        libxkbcommon libXi libXcursor libXinerama libXrandr libXScrnSaver
else
    err "Unsupported package manager. Install git, curl, a C compiler, ALSA, and X11 dev libraries manually."
fi

# Ensure Rust >= 1.87 and handle conflicting distro rustc/cargo
export PATH="$HOME/.cargo/bin:$PATH"

if command -v rustc >/dev/null 2>&1; then
    rustc_path="$(command -v rustc)"
    case "$rustc_path" in
        "$HOME/.cargo/bin/"*) ;;
        *)
            # Distro rustc found outside ~/.cargo/bin
            if command -v rustup >/dev/null 2>&1 || [ ! -d "$HOME/.rustup" ]; then
                printf '\nConflicting system Rust detected at %s (%s).\n' "$rustc_path" "$(rustc --version 2>/dev/null || echo unknown)"
                printf 'Do you want to remove the system rustc/cargo package and use rustup instead? [y/N]: '
                read -r ans || ans="n"
                case "$ans" in
                    [yY]|[yY][eE][sS])
                        if command -v apt-get >/dev/null 2>&1; then
                            run_root apt-get remove -y rustc cargo || true
                        elif command -v pacman >/dev/null 2>&1; then
                            run_root pacman -Rns --noconfirm rust || true
                        elif command -v dnf >/dev/null 2>&1; then
                            run_root dnf remove -y rust cargo || true
                        fi
                        ;;
                    *)
                        log "Keeping system Rust at $rustc_path."
                        ;;
                esac
            fi
            ;;
    esac
fi

need_rustup=0
if ! command -v rustc >/dev/null 2>&1 || ! command -v cargo >/dev/null 2>&1; then
    need_rustup=1
else
    ver="$(rustc --version 2>/dev/null | awk '{print $2}')"
    major="$(printf '%s' "${ver:-0.0}" | cut -d. -f1)"
    minor="$(printf '%s' "${ver:-0.0}" | cut -d. -f2)"
    if [ "${major:-0}" -lt 1 ] || { [ "${major:-0}" -eq 1 ] && [ "${minor:-0}" -lt 87 ]; }; then
        need_rustup=1
    fi
fi

if [ "$need_rustup" -eq 1 ]; then
    log "Installing / updating Rust toolchain (>= 1.87)..."
    if command -v rustup >/dev/null 2>&1; then
        if ! rustup show active-toolchain >/dev/null 2>&1; then
            rustup default stable
        else
            rustup update stable
            rustup default stable
        fi
    else
        curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain stable
        # shellcheck disable=SC1091
        . "$HOME/.cargo/env"
        rustup default stable
    fi
elif command -v rustup >/dev/null 2>&1 && ! rustup show active-toolchain >/dev/null 2>&1; then
    rustup default stable
fi

# Clone or update repository
if [ -f "./Cargo.toml" ] && grep -q 'bosco-tech-fpv' "./Cargo.toml" 2>/dev/null; then
    INSTALL_DIR="$(pwd)"
    log "Using current repository at $INSTALL_DIR"
elif [ -d "$INSTALL_DIR/.git" ]; then
    log "Updating Bosco Tech FPV in $INSTALL_DIR..."
    git -C "$INSTALL_DIR" pull --ff-only
else
    log "Cloning Bosco Tech FPV into $INSTALL_DIR..."
    mkdir -p "$(dirname "$INSTALL_DIR")"
    if [ -e "$INSTALL_DIR/.kept-by-uninstall" ]; then
        # only the player's files are there: the game comes to them
        new="$(mktemp -d "$INSTALL_DIR.XXXXXX")"
        git clone --no-checkout "$REPO_URL" "$new"
        mv "$new/.git" "$INSTALL_DIR/.git"
        rmdir "$new"
        # (writes over no file that is there)
        if ! git -C "$INSTALL_DIR" read-tree -m -u HEAD; then
            rm -rf "$INSTALL_DIR/.git"
            err "Files in $INSTALL_DIR are in the way, move them and try again."
        fi
        rm -f "$INSTALL_DIR/.kept-by-uninstall"
    else
        git clone "$REPO_URL" "$INSTALL_DIR"
    fi
fi

log "Building Bosco Tech FPV (release)..."
cd "$INSTALL_DIR"
test -s assets/audio/music_menu.wav && test -s docs/ASSETS.md || exit 1
cargo build --release

mkdir -p "$BIN_DIR" "$APP_DIR"
cat > "$BIN_DIR/bosco-tech-fpv" <<EOF
#!/usr/bin/env sh
set -eu
cd "$INSTALL_DIR"
if [ "\${1:-}" = "--update" ] || [ "\${1:-}" = "update" ]; then
    echo "Updating Bosco Tech FPV..."
    git pull --ff-only
    test -s assets/audio/music_menu.wav && test -s docs/ASSETS.md || exit 1
    cargo build --release
    echo "Update complete!"
    exit 0
fi
exec "$INSTALL_DIR/target/release/bosco-tech-fpv" "\$@"
EOF
chmod +x "$BIN_DIR/bosco-tech-fpv"

cat > "$APP_DIR/bosco-tech-fpv.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Bosco Tech FPV
Comment=Free FPV drone racing & freestyle simulator
Exec=$BIN_DIR/bosco-tech-fpv
Path=$INSTALL_DIR
Icon=$INSTALL_DIR/assets/logo.svg
Terminal=false
Categories=Game;Simulation;
EOF

cat > "$APP_DIR/bosco-tech-fpv-update.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Update Bosco Tech FPV
Comment=Pull the latest version and rebuild Bosco Tech FPV
Exec=$BIN_DIR/bosco-tech-fpv --update
Path=$INSTALL_DIR
Icon=$INSTALL_DIR/assets/logo.svg
Terminal=true
Categories=Game;Simulation;
EOF

log "Done! Launch 'Bosco Tech FPV' or 'Update Bosco Tech FPV' from your app menu, or run: $BIN_DIR/bosco-tech-fpv"
