#!/bin/sh
# Takes the pictures of the maps in the menus, assets/previews/<world>.jpg,
# with the game itself, without a display or a GPU (needs Xvfb and Mesa).
# Usage: tools/render_maps.sh [world...]   default: all of data/worlds.json,
# and the arenas of the mini games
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
    DesertLostTemple) echo "1 1440,45,110,1582,34,20" ;;
    WinterMood) echo "1 -110,45,-110,0,8,0" ;;
    WadiTemple) echo "1 -36,22,8,-105,10,-58" ;;
    CoveTown) echo "1 12,30,72,-70,8,-30" ;;
    Forges) echo "1 -110,40,-110,0,5,0" ;;
    Alizol) echo "1 110,40,-110,0,5,0" ;;
    CementFactory) echo "1 -85,32,-60,0,4,10" ;;
    PalosVerdes) echo "1 =-620,120,380,-250,50,-60" ;;
    MegaBando) echo "1 330,55,-90,150,5,80" ;;
    ChinaRace) echo "0 70,30,-60,-40,3,30" ;;
    IronMine) echo "1 -70,30,-70,0,8,10" ;;
    SpecialBeef) echo "0 110,40,-110,0,5,0" ;;
    Fjordland) echo "1 -60,80,160,20,0,-80" ;;
    BlockWorld) echo "1 110,40,-110,0,5,0" ;;
    # with a = in front: map coordinates instead
    Landwasser) echo "1 =-95,98,95,12,78,-4" ;;
    Etretat) echo "1 =-75,45,-600,20,22,-360" ;;
    RudersdorfWorks) echo "1 =-75,30,125,8,12,-10" ;;
    OderPowerhouse) echo "1 =78,34,92,0,24,-4" ;;
    SantaMonica) echo "1 =-150,46,215,10,-4,20" ;;
    ParisSeine) echo "1 =-185,62,190,10,118,-150" ;;
    Petra) echo "1 =-264,52,119,-287,58.5,127.6" ;;
    QuarryWorks) echo "1 =-30,46,60,190,-20,-60" ;;
    AlpineTarn) echo "1 =-42,34,62,62,40,-120" ;;
    CollegeCampus) echo "1 =-95,34,-10,-10,6,-110" ;;
    # the arenas of the mini games
    WindyMeadow) echo "1 =-60,13,60,0,8,0" ;;
    TheCage) echo "1 =-24,13,46,6,1,-14" ;;
    CampusTurf) echo "1 =-92,29,-28,-36,8,-95" ;;
    GoatPasture) echo "1 =-30,14,-34,4,0,4" ;;
    DriftYard) echo "1 =62,9,96,92,0,44" ;;
    DirtPark) echo "1 =-8,7,96,40,1,80" ;;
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

arenas=$(sed -n 's/^        name: "\([A-Za-z]*\)",$/\1/p' server/src/room/mini/arena.rs)
for world in $(sed -n 's/.*"world": *"\([^"]*\)".*/\1/p' data/worlds.json) $arenas; do
    case " ${*:-$world} " in
    *" $world "*)
        v=$(view "$world")
        # an arena with a game going on in it
        solo=
        case " $(echo $arenas) " in *" $world "*) solo="5:HARD:$world" ;; esac
        (cd "$tmp" && [ -z "$solo" ] || export TRYP_SOLO="$solo"; cd "$tmp" && DISPLAY=":$n" LIBGL_ALWAYS_SOFTWARE=1 TRYP_NOVSYNC=1 TRYP_NOCAL=1 TRYP_NOMENU=1 TRYP_AUTOSTART=1 \
            TRYP_MODE="${v%% *}" TRYP_PHOTO=1 TRYP_WIDX="$world" TRYP_CAM="${v#* }" TRYP_MAP_PIC="$out/$world.jpg" \
            timeout 300 "$bin" 2>&1 | grep '^map picture') || { echo "$world failed" >&2; exit 1; }
        ;;
    esac
done
du -cb "$out"/*.jpg | tail -1
