#!/bin/bash
# RESTART NOW from end to end, like a player does it, on a virtual display:
# an older version finds, downloads and installs a newer one from a local
# server, RESTART NOW is pressed, and the new one has to be in its menu.
#
#   tools/restart_test.sh build DIR   both versions, from the last commit
#   tools/restart_test.sh run DIR     git checkout and AppImage, mouse and
#                                     keyboard, with INSTANT REPLAY, with
#                                     recordings, and without
#
# With RESTART_DISPLAY=:99 it uses that X server instead of one of its own, for
# a real graphics card.
#
# Needs git, jq, curl, python3, Xvfb, openbox, xdotool; AppImages need FUSE.
set -eu
cmd=$1
W=$(mkdir -p "$2" && cd "$2" && pwd)

if [ "$cmd" = build ]; then
    src=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
    git clone -q --no-hardlinks "$src" "$W/hub"
    cd "$W/hub"
    git checkout -q -B main
    # debug assertions let the updater ask the local server
    export CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS=false
    export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
    for v in old new; do
        [ $v = old ] || git -c user.name=t -c user.email=t@example.invalid commit -q --allow-empty -m "The new version"
        cargo build --release --offline
        packaging/appimage/build.sh
        packaging/manifest.sh
        rm -rf "${W:?}/$v"
        mv dist "$W/$v"
    done
    rm -rf target
    exit
fi

old=$(jq -r .commit "$W/old/update.json")
new=$(jq -r .commit "$W/new/update.json")
export DISPLAY=${RESTART_DISPLAY:-:97} vblank_mode=0 HOME="$W/home" BOSCO_MP_HOST=127.0.0.1:1
export BOSCO_UPDATE_URL=http://127.0.0.1:8397 BOSCO_UPDATE_REPO="$W/hub"
mkdir -p "$HOME" "$W/bin"
# a conversion to MP4 that takes longer than anybody waits
printf '#!/bin/sh\nfor f; do :; done\necho x >"$f"\nexec sleep 600\n' >"$W/bin/ffmpeg"
chmod +x "$W/bin/ffmpeg"
export PATH="$W/bin:$PATH"
printf 'pcm.!default { type null }\nctl.!default { type null }\n' >"$HOME/.asoundrc"
X=
if [ -z "${RESTART_DISPLAY:-}" ]; then
    export LIBGL_ALWAYS_SOFTWARE=1
    Xvfb :97 -screen 0 1280x800x24 +extension GLX >/dev/null 2>&1 &
    X=$!
fi
python3 -I -m http.server -b 127.0.0.1 -d "$W/new" 8397 >/dev/null 2>&1 &
S=$!
trap 'kill $X $S 2>/dev/null; pkill -f "[b]osco-tech-fpv( |$)" || true' EXIT
sleep 2
openbox >/dev/null 2>&1 &
sleep 1

keys() { for k; do xdotool keydown "$k"; sleep 0.15; xdotool keyup "$k"; sleep 0.45; done; }
click() { # x y in the window
    local id; id=$(xdotool search --name '^BOSCO TECH FPV$' | tail -1)
    xdotool mousemove --window "$id" $(($1 - 4)) "$2"; sleep 0.2
    xdotool mousemove --window "$id" "$1" "$2"; sleep 0.3
    xdotool mousedown 1; sleep 0.12; xdotool mouseup 1
}
until_() { # seconds, what, command
    local i=0 n=$(($1 * 5)) what=$2; shift 2
    until "$@" >/dev/null 2>&1; do
        i=$((i + 1))
        [ $i -lt $n ] || { echo "FAILED: $what"; "${DUMP:-true}"; exit 1; }
        sleep 0.2
    done
}
windows() { xdotool search --onlyvisible --name '^BOSCO TECH FPV$' | wc -l; }
# every recording is there, finished, and no half MP4
videos() { # folder, how many
    python3 -I - "$1" "$2" <<'P'
import glob, os, sys
v = glob.glob(sys.argv[1] + "/data/videos/*")
ok = len(v) == int(sys.argv[2])
for f in v:
    b = open(f, "rb").read()
    ok &= f.endswith(".avi") and b[:4] == b"RIFF" and int.from_bytes(b[4:8], "little") == len(b) - 8 and b"idx1" in b
sys.exit(not ok and "videos: " + ", ".join(f"{os.path.basename(f)} {os.path.getsize(f)}" for f in v))
P
}
gone() { ! kill -0 "$1" 2>/dev/null; }

round() { # kind options how recordings
    local d="$W/run" say="$1, $3, options $2${4:+, recording}" pid state log rec=${4:-} home
    rm -rf "$d"; mkdir -p "$d"
    if [ "$1" = git ]; then
        git clone -q "$W/hub" "$d/game"
        git -C "$d/game" reset -q --hard "$old"
        mkdir -p "$d/game/target/release"
        cp "$W/old/bosco-tech-fpv-linux-x86_64" "$d/game/target/release/bosco-tech-fpv"
        echo "$2" >"$d/game/options.json"
        cd "$d/game"
        set -- "$1" "$2" "$3" ./target/release/bosco-tech-fpv
        state="$d/game/target/release" home="$d/game"
    else
        mkdir -p "$d/saves"
        cp "$W/old/Bosco-Tech-FPV-x86_64.AppImage" "$d/My Bosco.AppImage"
        echo "$2" >"$d/saves/options.json"
        cd "$d"
        export BOSCO_SAVE_DIR=saves # from the folder it is started in
        set -- "$1" "$2" "$3" "./My Bosco.AppImage"
        state="$d/saves" home="$d/saves"
    fi
    log="$d/log.txt"
    "$4" "two words" </dev/null >"$log" 2>&1 &
    pid=$!
    until_ 90 "$say: the old version draws" grep -q "^tick 8 " "$log"
    sleep 2
    keys Escape
    # one being converted, one still running
    [ -z "$rec" ] || { keys F9; sleep 2; keys F9; sleep 2; pgrep -f "sleep 600" >/dev/null || { echo "FAILED: $say: no conversion"; exit 1; }; keys F9; }
    keys a s s s Return
    until_ 30 "$say: it finds the new one" grep -q "$new" "$state/update-state.json"
    sleep 1.5
    keys Return
    until_ 60 "$say: it is downloaded" grep -qE '"(staged|pending)":\{' "$state/update-state.json"
    sleep 4
    if [ "$3" = mouse ]; then click 394 642; else keys Return; fi
    until_ 25 "$say: the old one ends" gone $pid
    until_ 90 "$say: the new one is in its menu" grep -q "update: running $new" "$state/restart.log"
    [ "$(windows)" = 1 ] || { echo "FAILED: $say: $(windows) windows"; exit 1; }
    sleep 1
    pid=$(pgrep -f "[b]osco-tech-fpv two words$" | tail -1)
    [ -n "$pid" ] || { echo "FAILED: $say: the arguments are lost"; exit 1; }
    ! pgrep -f -- "[-]-restart-after" >/dev/null || { echo "FAILED: $say: the helper stays"; exit 1; }
    ! grep "chosen by the environment" "$state/restart.log" || { echo "FAILED: $say: the choice of the card became the player's"; exit 1; }
    grep "^graphics card" "$state/restart.log" | sed 's/^/    /'
    if [ "$1" = git ]; then
        [ "$(git rev-parse HEAD)" = "$new" ] || { echo "FAILED: $say: wrong commit"; exit 1; }
    else
        [ "$(readlink "/proc/$pid/cwd")" = "$d/saves" ] || { echo "FAILED: $say: other settings"; exit 1; }
        [ "$(grep -c 'fuse\..*Bosco\|\.mount_My' /proc/mounts)" -le 1 ] || { echo "FAILED: $say: old mounts stay"; exit 1; }
    fi
    if [ -n "$rec" ]; then
        videos "$home" 2 || { echo "FAILED: $say: the videos"; exit 1; }
        ! pgrep -f "sleep 600" >/dev/null || { echo "FAILED: $say: the conversion goes on"; exit 1; }
    fi
    # and QUIT works, with all of that too
    keys Escape
    [ -z "$rec" ] || { keys F9; sleep 2; keys F9; sleep 2; keys F9; }
    keys a s s s s Return
    until_ 15 "$say: QUIT ends it" gone "$pid"
    [ -z "$rec" ] || videos "$home" 4 || { echo "FAILED: $say: the videos after QUIT"; exit 1; }
    echo "ok: $say"
}

for kind in ${KINDS:-git appimage}; do
    for options in '{"replay_buf":1}' '{}'; do
        for how in ${HOW:-mouse keys}; do
            (round "$kind" "$options" "$how")
        done
    done
    (round "$kind" '{"replay_buf":1}' keys recording)
done
