#!/bin/sh
# Takes the pictures of the maps in the menus, assets/previews/<world>.jpg,
# with the game itself, without a display or a GPU (needs Xvfb and Mesa).
# Usage: tools/render_maps.sh [world...]   default: all of data/worlds.json
# A new map gets a line with a good view below; without one it is seen from
# above its start.
set -e
cd "$(dirname "$0")/.."
root=$(pwd)
out=${OUT:-$root/assets/previews}
bin=${BIN:-$root/target/release/bosco-tech-fpv}
[ -x "$bin" ] || cargo build --release

# 0 with the gates of a race or 1 without, then camera x,height,z and what it
# looks at x,height,z: metres from the start pad, heights above the ground there
view() {
    case $1 in
    QuarryValley) echo "1 100,42,-110,-10,8,0" ;;
    AlpineRide) echo "1 -110,55,110,0,25,-20" ;;
    DesertLostTemple) echo "1 1440,45,110,1582,34,20" ;;
    WinterMood) echo "1 -110,45,-110,0,8,0" ;;
    SanCarlo) echo "1 -130,45,-130,0,5,0" ;;
    Forges) echo "1 -110,40,-110,0,5,0" ;;
    Stadium) echo "0 40,14,45,-40,3,-20" ;;
    Alizol) echo "1 110,40,-110,0,5,0" ;;
    Bardwell) echo "1 -70,30,-80,0,8,0" ;;
    CementFactory) echo "1 -85,32,-60,0,4,10" ;;
    Luminy) echo "1 -70,30,80,0,4,0" ;;
    MegaBando) echo "1 330,55,-90,150,5,80" ;;
    Rudersdorf) echo "1 110,40,-110,0,8,0" ;;
    ChinaRace) echo "0 70,30,-60,-40,3,30" ;;
    IronMine) echo "1 -70,30,-70,0,8,10" ;;
    61RA) echo "0 -70,14,20,-15,8,-60" ;;
    Paris) echo "1 100,40,80,-20,4,100" ;;
    Disney) echo "1 -90,30,70,0,2,0" ;;
    Festival) echo "1 -170,35,230,-60,3,120" ;;
    SpecialBeef) echo "0 110,40,-110,0,5,0" ;;
    OderTwins) echo "1 -40,30,-400,54,60,-590" ;;
    Fjordland) echo "1 -60,80,160,20,0,-80" ;;
    BlockWorld) echo "1 110,40,-110,0,5,0" ;;
    # with a = in front: map coordinates instead
    Landwasser) echo "1 =-95,98,95,12,78,-4" ;;
    Etretat) echo "1 =-75,45,-600,20,22,-360" ;;
    Petra) echo "1 =-264,52,119,-287,58.5,127.6" ;;
    *) echo "1 60,30,90,0,5,-20" ;;
    esac
}

# a folder of its own: the best graphics at noon, and no options are touched
tmp=$(mktemp -d)
xvfb=
trap 'kill $xvfb 2>/dev/null; rm -rf "$tmp"' EXIT
mkdir -p "$out" "$tmp/data"
ln -s "$root/assets" "$tmp/assets"
for f in "$root"/data/*; do ln -s "$f" "$tmp/data/"; done
echo '{"version":3,"time_of_day":2,"vtx":false,"rscale":2,"rt":4,"foliage_q":3,"grass_q":4,"water_q":2,"post_fx":2,"view_dist":3}' >"$tmp/options.json"
# the first free display number
n=90
while [ -e "/tmp/.X11-unix/X$n" ]; do n=$((n + 1)); done
Xvfb ":$n" -screen 0 1280x720x24 +extension GLX >/dev/null 2>&1 &
xvfb=$!
sleep 2

i=0
for world in $(sed -n 's/.*"world": *"\([^"]*\)".*/\1/p' data/worlds.json); do
    case " ${*:-$world} " in
    *" $world "*)
        v=$(view "$world")
        (cd "$tmp" && DISPLAY=":$n" LIBGL_ALWAYS_SOFTWARE=1 TRYP_NOVSYNC=1 TRYP_NOCAL=1 TRYP_NOMENU=1 TRYP_AUTOSTART=1 \
            TRYP_MODE="${v%% *}" TRYP_PHOTO=1 TRYP_WIDX=$i TRYP_CAM="${v#* }" TRYP_MAP_PIC="$out/$world.jpg" \
            timeout 300 "$bin" 2>&1 | grep '^map picture') || { echo "$world failed" >&2; exit 1; }
        ;;
    esac
    i=$((i + 1))
done
du -cb "$out"/*.jpg | tail -1
