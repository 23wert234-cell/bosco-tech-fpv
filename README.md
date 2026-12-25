# BOSCO TECH FPV

A free drone-flying game for Linux, written in Rust. It is a fan-made remake
of TRYP FPV: pick a map, sit on the start pad, and race through the glowing
gates as fast as you can — or switch to freestyle and do tricks over maps
modelled on real places. Fly with a keyboard, a gamepad, or an FPV radio.

What you get:

- 24 maps: racing circuits and freestyle spots based on real locations, plus
  Block World, a map made of one-metre blocks, nine real places built from
  open survey data: the Landwasser Viaduct, the cliffs of Étretat, Petra, the
  ruined works of Rüdersdorf, a power station by the Oder, Paris around the
  Eiffel Tower, Santa Monica around its college, the cliffs of Palos Verdes
  with a golf course, and Bosco Tech, a high school campus; and two maps on
  real ground in the Alps, a quarry and a mountain lake
  ([how they were made, and credits](docs/PLACES.md))
- 14 aircraft: nine multirotors, from a 65 mm whoop to an X-class, and five
  fixed-wing planes
- Screenshots, video recording and instant replay, on any key or pad button
- Race mode (gates, timer, medals) and freestyle mode (trick scoring)
- Dogfights, online or against bots of four levels
- Five mini games, online or against bots: ribbon cutting, drone ball, goat
  herding, drift chase, dirt bikes
- A map editor, and custom games to keep, export and import as files
- First-person FPV camera plus chase camera; acro and angle flight
- A calibration screen at first launch for gamepads and FPV radios
- Synthesized menu music, propeller, wind, impacts and race signals

**Asset rights:** [Inventory and credits](docs/ASSETS.md). Legacy maps,
placements, courses and some tuning values still come from TRYP FPV.
Commercial redistribution is unresolved. Earlier development rounds below
record historical extractions; the current tree replaces those sounds and
textures and removes the unused UE interface exports. Rendered previews
still depict their respective maps.

From the repository root use `python3 -I tools/own_audio.py` and
`python3 -I tools/own_materials.py` (NumPy, Pillow) to regenerate the audio,
signs and materials. The latter uses the CC0 ambientCG sources credited below.
Run `python3 -I tools/test_assets.py` to check inventory coverage.
`python3 -I tools/check_audio.py OUTPUT` writes a local listening page,
RMS and peak levels, spectral plots and loop checks for the new sounds.
The native mixer reads PCM16; the website uses browser decoding of FLAC
or WAV for these clips. Check the mix by ear on both platforms.

![All aircraft](docs/drones/all.jpg)

Map data of the real places: © OpenStreetMap contributors (ODbL); Source:
Federal Office of Topography swisstopo; IGN – LiDAR HD, BD TOPO and BD ORTHO (Licence Ouverte 2.0);
© GeoBasis-DE / LGB, dl-de/by-2-0, data changed;
Copernicus WorldDEM-30 © DLR e.V. 2010-2014 and © Airbus Defence and Space GmbH
2014-2018, provided under COPERNICUS by the European Union and ESA; all rights
reserved. Details in [docs/PLACES.md](docs/PLACES.md) and, for the scanned
materials (CC0) of Quarry Valley, [docs/LOOK.md](docs/LOOK.md).

## Download (Linux x86_64)

Get
[Bosco-Tech-FPV-x86_64.AppImage](https://github.com/23wert234-cell/bosco-tech-fpv/releases/download/appimage-latest/Bosco-Tech-FPV-x86_64.AppImage),
then:

```sh
chmod +x Bosco-Tech-FPV-x86_64.AppImage
./Bosco-Tech-FPV-x86_64.AppImage
```

GitHub Actions rebuilds it on every push to `main`; a `v*` tag gets a release
of its own. Settings, ghosts and leaderboards are kept in
`~/.local/share/bosco-tech-fpv-appimage` (`BOSCO_SAVE_DIR` changes that). To
update, use HOME > UPDATE in the game.

## Install and run

You need a 64-bit Linux with a desktop (X11 or Wayland), a Rust compiler and
a C compiler. Then copy-paste the block for your distribution.

Things you should already have on any normal desktop machine: `git` (to clone
and update this repo), `sudo` or `su` (to install packages — the commands
below use `sudo`; if your account can only `su`, run the install line as
`su -c '...'` or switch to root first), and network access. If one of those
is missing, that is the first thing to fix; everything in the distribution
blocks below is what this project actually adds.

The Rust toolchain itself must be **1.87 or newer**. Older toolchains fail
while compiling `fontdue` with `use of unstable library feature
integer_sign_cast`; `rustup update` (or a fresh `rustup` install) fixes it.

### Arch Linux (and Manjaro, EndeavourOS, …)

```sh
sudo pacman -S --needed rust cargo alsa-lib libx11 mesa libxkbcommon \
     libxi libxcursor libxinerama libxrandr libxss
git clone https://github.com/23wert234-cell/bosco-tech-fpv.git
cd bosco-tech-fpv
cargo run --release
```

### Debian / Ubuntu / Linux Mint

```sh
sudo apt install cargo build-essential libasound2-dev \
     libxkbcommon0 libxi6 libxcursor1 libxinerama1 libxrandr2 libxss1
git clone https://github.com/23wert234-cell/bosco-tech-fpv.git
cd bosco-tech-fpv
cargo run --release
```

If your apt says `libasound2-dev` is unknown (Ubuntu 24.04 renamed some
packages), use `libasound2t64` and `libasound2-dev` from the same release.

### Fedora

```sh
sudo dnf install cargo gcc alsa-lib-devel libX11-devel mesa-libGL-devel \
     libxkbcommon-devel libXi-devel libXcursor-devel libXinerama-devel \
     libXrandr-devel libXss-devel
git clone https://github.com/23wert234-cell/bosco-tech-fpv.git
cd bosco-tech-fpv
cargo run --release
```

### Other distributions

Same recipe with your package manager: a Rust compiler (`cargo`), a C
compiler (`gcc`), the ALSA development files (`alsa-lib-devel` or
`libasound2-dev`), and the X11 runtime libraries. The X11 ones are loaded by
name at startup: `libX11`, `libGL`, `libxkbcommon`, `libXi`, `libXcursor`,
`libXinerama`, `libXrandr`, `libXss`. If the game starts and prints
`LibraryNotFound(libxkbcommon…)` or similar, install exactly that library.

### Using Wayland

The game speaks X11 and runs through XWayland, which GNOME and KDE start
automatically. If yours is missing, install `xorg-xwayland` (Fedora) or
`xwayland` (Debian, Arch).

### If it panics with `XOpenDisplay() failed`

The panic means the game could not open an X connection — nothing is wrong
with the build. Triage with `echo $DISPLAY` (empty confirms the diagnosis)
and `echo $XDG_SESSION_TYPE`:

- **Wayland without XWayland:** install `xwayland` (Debian, Arch) or
  `xorg-xwayland` (Fedora), or log in to an X11 session from the login
  screen.
- **A root shell on a user's desktop:** root does not have the desktop
  user's X cookie. Run the game as the desktop user, or as that user run
  `xhost +local:` and then `sudo -E ./target/release/bosco-tech-fpv`, or
  `export XAUTHORITY=/home/<user>/.Xauthority DISPLAY=:0`.
- **Headless or plain SSH:** there is no X at all. Install Xvfb
  (`sudo apt install xvfb`) and run
  `xvfb-run -a ./target/release/bosco-tech-fpv`. Audio will not work there;
  rendering and the HUD are fine.

### Starting the game

```sh
cargo run --release          # builds into target/ and starts it
# or, once built:
./target/release/bosco-tech-fpv
```


### Windows

Requirements for building and running on Windows 10/11 (issue #233):

- **Toolchain**: Rust **1.87 or newer** via `rustup` with the MSVC toolchain (`x86_64-pc-windows-msvc`) and Git for Windows.
- **Build & run**:

```sh
git clone https://github.com/23wert234-cell/bosco-tech-fpv.git
cd bosco-tech-fpv
cargo run --release
```

- **Controllers & FPV radios**: `src/main.rs` includes a zero-dependency `winmm.dll` (`joyGetPosEx`) backend under `#[cfg(target_os = "windows")]` that polls USB HID gamepads and FPV radios (`JOYSTICKID1..15`), alongside the Linux `/dev/input/js*` backend.
- **Verification status**: Cross-platform `winmm.dll` support is compiled in. The whole crate (including the `cfg(target_os = "windows")` paths) also passes `cargo check --release --target x86_64-pc-windows-gnu` with zero warnings of our own, and the winmm backend now shares the unix pad-unplug bookkeeping. A GitHub Actions workflow that builds and tests on `windows-latest` is prepared but not yet landed: the repo token lacks the `workflow` scope, so every write path under `.github/workflows/` 404s. Full end-to-end verification on a physical Windows PC (DPI scaling, WASAPI audio, and live controller run) is still pending (#233).

### In the browser

`docker compose up -d --build bosco-web`, then open http://127.0.0.1:8090.
It also runs on phones and tablets, with sticks on the screen or a Bluetooth
controller. More in [web/README.md](web/README.md).

### Updating the game

A green NEW at HOME > UPDATE means that there is a newer version. The page
behind it shows what changed, downloads the version GitHub has already built
(nothing is compiled), checks it and offers a restart; LATER uses it at the
next start. It works for the AppImage and for a clone on Linux x86_64 that is
on `main` without changes of its own; any other clone is left alone. The game
looks for new versions every few hours; OPTIONS > UPDATE CHECK turns that off.

After such an update start the game with `./target/release/bosco-tech-fpv`:
`cargo run` would compile it again. To compile the newest version yourself,
which takes many minutes, run `./update.sh`, or:

```sh
git pull
cargo run --release
```

Your settings (`options.json`) and controller calibration (`controller.json`)
survive updates.

### First launch

The game asks to calibrate your controller: choose GAME CONTROLLER or FPV
RADIO CONTROLLER and follow the on-screen prompts (move the sticks to every
corner, then confirm). You can skip and calibrate later from the OPTIONS tab.
In OPTIONS you can change volume, expo, rate profile, wind, sticks overlay,
pitch invert, field of view, sensitivity, deadzone, music and night mode;
settings are saved to `options.json` next to the game.

### After a crash

A quad stays where it falls, as in reality, and the clock runs on:

1. Throttle down. Until then the motors stay off.
2. If it lies on its back, push the roll or pitch stick: the motors turn it over.
3. Take off again. There is no other penalty than the time that took.

If it is stuck, or you don't want to, hold BACKSPACE (left shoulder button on a
gamepad, START on a touch screen, or throttle down and full yaw on any
controller or radio) to go back to the start pad. Gates you passed stay passed
and the clock runs on. In a race it costs 2 s, and if the next gate is nearer to
the pad than to you, also the time for the metres saved at 8 m/s, so that a crash
is never a short cut. The price is on the screen: BACK TO START +7.4 s. The key
and the button can be changed in OPTIONS > CONTROLS. This happens by itself only if the quad is lost in
water or falls out of the world. Aeroplanes can't take off from a wreck and always go back to
their launch, for the same price.

OPTIONS > DRONE GARAGE > AFTER A CRASH: QUICK puts you back into the air at the
last gate for 2 s, as earlier versions did. Races online are REAL for everybody,
whatever is chosen; Freestyle online is as you choose. Dogfight and Kamikaze always have
their own respawn.

### Graphics settings

On a Linux laptop with built-in graphics and an NVIDIA card (NVIDIA's own
driver) the game uses the NVIDIA card. GRAPHICS CARD at the end of VIDEO
SETTINGS switches to POWER SAVING, the built-in one, from the next start on,
and shows the card in use. If you set `__NV_PRIME_RENDER_OFFLOAD`,
`__GLX_VENDOR_LIBRARY_NAME` or `DRI_PRIME` yourself, nothing is changed.

![The campus before and after](docs/pr/light-campus.jpg)

**RT LIGHTING** sets light, shadows, reflections and surfaces: LOW is the old
look, MEDIUM the default, HIGH and ULTRA are for strong cards. If the game runs
too slowly it goes down a step and says so; LOWER IF SLOW turns that off.
`cargo run --release -- --benchmark` measures every step on your machine in
about a minute and writes `benchmark.txt`. The website keeps the old look.
[More on the light](docs/LIGHT.md), [other maps](docs/pr/light-maps.jpg).

**VSYNC** (ON by default) shows each frame with a refresh of the screen: no
tearing, less heat, and never more frames than the screen has. OFF shows what
your computer can really do, up to MAX FPS, and may tear. It works at once.
Under Wayland the desktop may hold the screen's rate anyway, mainly in full
screen with NVIDIA drivers before 545. On the website the browser decides.
[Picture](docs/pr/vsync.jpg).

VIDEO SETTINGS has presets and separate rows, so you can trade looks for frame
rate one thing at a time. The nature rows are:

- **FOLIAGE QUALITY** (LOW to ULTRA): detail and distance of trees and bushes.
- **GRASS** (OFF to ULTRA): how much grass is drawn, and how far out.
- **WATER QUALITY** (LOW to HIGH): waves, reflections and shoreline foam.

Water is not solid: a drone that goes in is lost, and you start again from the
last gate or the pad.

### Explosions

OPTIONS > EXPLOSIONS sets how a Kamikaze explosion looks and sounds. The
panel beside the rows plays the current choice.

![All explosion types](docs/explosions.jpg)

| Type | |
|---|---|
| CLASSIC | what the game always had, and the default |
| MUSHROOM CLOUD | a tall stem with a rolling cap, stays longest |
| FIREBALL | a boiling ball of fire, black smoke, small flames left on the ground |
| SHOCKWAVE | a clear shell and a wall of dust race outwards, no fire |
| CLUSTER | a small burst, then fourteen more around it |
| FIREWORKS | coloured stars, then three rockets that burst above |
| PLASMA | a cyan and violet ball with crawling bolts |
| CONFETTI | a party popper: paper flutters down with the wind and lies there a while |
| BLOCKY | cubes that change size and colour in steps |

- **EXPLOSION TYPE**: one of these, or RANDOM for another one each time.
- **EXPLOSION SIZE** (SMALL to HUGE): only the picture and the sound. Blast
  radius, crater, damage and score are the same for every type and size. With
  others on the map it is drawn at most a little larger than normal.
- In multiplayer everybody sees the type and size its pilot chose; aircraft
  shot down in a Dogfight go off in your own type, always small.
- **EXPLOSION PARTICLES** (LOW to ULTRA): fewer are faster. The presets in
  VIDEO SETTINGS set it too.
- **REDUCED FLASHES**: light swells instead of flashing. Even without it there
  are never more than three flashes a second.

The types live in `src/boom.rs`. Nothing passes 6000 particles or lets smoke
cover the picture more than 17 times (ULTRA; 3500 and 11 on HIGH). What each
type costs:
`cargo test --release cost_table -- --ignored --nocapture`.

## Map editor and custom games

![The map editor](docs/pr/editor.jpg)

CREATION > MAP EDITOR > NEW MAP: choose a landscape, click gates onto the
ground, put buildings, containers, ramps, trees and vehicles around them, press
F5 to fly it and Esc to go on building. Everything can be undone, the map saves
itself. GAME sets race or freestyle, laps, time of day, wind and drone.

SOLO > CUSTOM GAMES flies them, with records and a ghost of their own. EXPORT AS
A FILE writes a `.bosco` file to pass on, COPY SHARE CODE a text for a chat; open
one with OPEN A .BOSCO FILE or drop it on the window. It works the same on the
desktop and in the browser. On phones custom maps can be flown, not built.
The first track in 6 steps, keys, file format, limits:
[docs/CUSTOM_MAPS.md](docs/CUSTOM_MAPS.md).

## Multiplayer

MULTIPLAYER in the menu: set a pilot name and the server address
(`host:port`), then pick racing, freestyle, kamikaze, dogfight or the mini games. Everybody on a server
flies the same map; hold TAB for the pilots, to vote for the next map (1-3) or
to say something (4-8). Name and address are kept in `multiplayer.json`.

**Dogfight.** Shoot the others down; 15 kills or the most after 5 minutes win
the round, then everybody votes for the next map (1-3). `Space` or controller
button 5 fires, both can be changed in the key binding settings; the browser's
touch controls have a FIRE button.

- The guns look where the camera looks, so its tilt decides how you attack. The
  mark shows where the shots end, also in the chase view.
- The usual gun: 10 shots a second reach 250 m. A hit takes 10 of 100 health, less beyond
  100 m. Hot guns spread, and lock for 3 seconds after 2 seconds of steady fire:
  shoot in bursts.
- After a respawn you are protected for 3 seconds in the air, until your first
  shot. A crash within 6 seconds of a hit is the shooter's kill.
- Hold TAB for the scores. Alone the guns work too.

**Mini games.** MULTIPLAYER > MINI GAMES SERVER, or SOLO > MINI GAMES against bots. A
game has no end: it goes on until the pilots vote for another one (hold TAB, then
1-5; more than half of them decide, alone it is at once). Come and go at any time;
scores belong to the pilot and run on. A crash only costs a moment.

| | |
|---|---|
| `RIBBON CUTTING` | everybody trails a ribbon of 24 m; fly through those of the others. A cut is a point, and the ribbon grows again |
| `DRONE BALL` | two teams push a ball as big as a car into the other goal, from hits as hard as you fly. A goal is 3 points, the pass before it 1. Multirotors only; an aeroplane is swapped for a loan. Two places: a cage and the turf of the campus |
| `GOAT HERDING` | goats run from aircraft: drive them into the pen in your colour, a point each |
| `DRIFT CHASE` | keep drifting cars in the picture, close, in the middle and steady: up to 10 points a second, more in a slide, and up to three times as much in a long take |
| `DIRT BIKES` | the same with motocross riders: 2.5 times as much in a jump, 4 times for a trick |

How they work and how to add a place: [docs/MINIGAMES.md](docs/MINIGAMES.md).

**Loadout.** MULTIPLAYER > LOADOUT (or the last row of SOLO > DOGFIGHT) keeps an
aircraft of its own for Dogfight and another for Kamikaze. USE GARAGE DRONE, the
default, flies the one from OPTIONS > DRONES; with OWN DRONE the rows of the garage
appear, and your garage drone is back when you leave. In Kamikaze this changes
looks and handling only, the blast is the same for everybody. For Dogfight there is
also the colour of your tracers and the gun:

| Gun | Damage (of 100) | Shots/s | Reach | |
|---|---|---|---|---|
| `BALANCED` | 10, less beyond 100 m | 10 | 250 m | good at everything, best at nothing |
| `RAPID` | 7, less beyond 60 m | 17 | 160 m | forgives a bad aim; short reach, soon hot |
| `HEAVY` | 34, less beyond 120 m | 2.2 | 200 m | three hits; a miss costs half a second |
| `SCATTER` | 8 x 5, less beyond 25 m | 2 | 90 m | hard to miss with up close, useless from afar |
| `LONG RANGE` | 20, less beyond 300 m | 3.3 | 400 m | precise; the slowest kill close by |

The aircraft on that page fires the gun at a target 30 m away, with its real rate,
spread and heat; `G` lets you hear it. Another gun comes with the next respawn. The server decides about damage, rate and
heat. An older server only has `BALANCED`. Bots always use that one.

**Bots.** SOLO > DOGFIGHT is the same fight offline, with the same rules, against
1 to 7 bots of a level and on a map of your choice. It can be paused; the last
choice is kept. On a server bots can fill the empty places (`MP_BOTS`, off
unless set): one goes when a pilot joins, and one comes back 3 s after a pilot
has left. They are called `BOT ...`, are drawn in amber with their level, and
neither vote nor keep a room open.

Bots fly the same aircraft with the same sticks, guns, heat and health as you, and
have to see somebody (in front, near by, nothing in between) or hear shots before
they fight. The levels differ in skill only:

| | |
|---|---|
| `EASY` | slow to notice and to turn, wide of the mark, long bursts and long breaks |
| `MEDIUM` | leads its target a little, dodges now and then, fires in bursts |
| `HARD` | fast, weaves in an attack, picks its targets, takes cover when hurt |
| `ACE` | aims well from far, watches its heat, always moving; still has lapses |
| `MIXED` | some of each |

A server for all modes:

```sh
MP_BIND=127.0.0.1:7777 cargo run --release --manifest-path server/Cargo.toml
docker compose up -d --build     # or one per mode, ports 7777 to 7780
```

| Server variable | |
|---|---|
| `MP_BIND` | address and port, `0.0.0.0:7777` |
| `MP_MODE` | mode of clients that don't ask for one (never `DOGFIGHT` or the mini games) |
| `MP_WEB_DIR` | also serve these files, e.g. the browser version |
| `MP_MAX_CONNS`, `MP_MAX_PER_IP` | 512 and 32 connections |
| `MP_TRUST_PROXY=1` | take addresses from `X-Forwarded-For`; only behind a proxy |
| `MP_BOTS` | Dogfight: bots join until there are this many pilots, 0 (none) to 8 |
| `MP_MINI_BOTS` | the same for the mini games, 4 unless set |
| `MP_BOT_LEVEL` | `EASY`, `MEDIUM`, `HARD`, `ACE` or `MIXED` (the default) |
| `MP_CHECK` | `on` (the default): shots through walls and impossible movements don't count; `log`: they are only noted in the log; `off` |

The server has no flight model, so the game of one of the pilots flies the bots. While
all pilots have games from before the bots, there are none.

In Dogfight and Kamikaze the server knows what is solid on each map and checks shots
and movements, see [Checks](docs/PROTOCOL.md#checks). It can't tell who aims with the
help of a program or sees through walls. Its maps are in `server/src/maps`. After a
change to a world, or for a new one (add it to `MAPS` in `server/src/votes.rs`), make
them again; a test fails if they no longer match, and maps without a file aren't checked:

```sh
cargo test --release make_server_maps -- --ignored
```

The same port speaks plain TCP, WebSocket (`/ws`) and the HTTP calls of older
games, see [docs/PROTOCOL.md](docs/PROTOCOL.md). In the game
`TRYP_MP_HOST` (or `TRYP_MP_HOST_RACING`, `_FREESTYLE`, `_KAMIKAZE`,
`_DOGFIGHT`, `_MINIGAMES`) overrides the address and `TRYP_MP=0..4` joins at start.
`TRYP_SOLO=3:HARD:ParisSeine` starts a fight against bots, with the name of an arena
(`TRYP_SOLO=5:HARD:TheCage`) a mini game.

## Developer notes

Building in a minimal container needs the X11/GL/Xkb libraries at *runtime*
only (they are dlopen-ed, absent from `ldd`), plus a real `libasound.so` at
build time. Verified runtime set on Debian bookworm: `libx11-6 libgl1
libglx-mesa0 libasound2 libxkbcommon0 libxi6 libxcursor1 libxinerama1
libxrandr2 libxss1`; with only the first four you get
`LibraryNotFound(DlOpenError("libxkbcommon.so.0.0.0.0"))`.

Headless verification runs the game in a throwaway debian:bookworm container
(`/data/agent-home/shotbox/ctx/`, docker compose) with Xvfb on `:99`; the game
writes a png via `TRYP_SHOT=<path>` + `TRYP_SHOT_FRAME=<n>`. Headless has no
PCM device — quad-snd panics harmlessly on its own thread.

## Controls

- Gamepad or radio (standard Mode-2 layout: left stick throttle + yaw,
  right stick pitch + roll), or keyboard: W/S throttle, A/D yaw, arrow keys
  pitch and roll.
- Phone or tablet (browser version): the left thumb has throttle and yaw, the
  right one pitch and roll, and the throttle stays where you leave it. Stick
  mode 1-4, size and visibility are in OPTIONS > CONTROLS > TOUCH STICKS.
- Bluetooth controllers and radios work as well: pair them in the system's
  settings, then press a button in the game.
- `C` switches first-person / chase camera, `V` angle / acro mode, `R` puts
  the drone back on its feet.
- `B` and `X` cycle the wind strength and the control rates in flight.
- Main menu: W/S or arrows pick a row, A/D or arrows switch tabs, Enter or
  click launches, QUIT exits. `Esc` pauses mid-race.

### Flying the wings

The five fixed-wing planes (OPTIONS > DRONES) use the same sticks, but they
only stay up while air flows over the wing:

- Raise the throttle past a third and the launcher throws the plane into the
  air. After a landing, close the throttle first; the yaw stick then turns the
  launcher.
- Angle mode is the easy way in: roll sets the bank, pitch the climb. In acro
  the sticks set turn rates, as far as the control surfaces can deliver them.
- Never flown a plane? Take the TRAINER 1400mm: it is slow, stalls gently
  straight ahead, and in acro it levels itself when you let go of the sticks.
  Like the bush plane it has wheels and rolls off a level strip by itself.
- Too slow, or pulling too hard, and the wing stalls: STALL flashes and the
  picture shakes. Let go of the stick and add throttle.
- The speed on the display is airspeed, with the climb rate below it.
- The cockpit warns you, see below.
- A slow, level belly landing is fine. Wing tips and noses break.
- `H` (return to home) flies the plane back and circles over the pad.
- Best times and ghosts are kept apart from the multirotors'.

### Cockpit alarms

The planes have warning sounds in two sets, in the style of Boeing and in the
style of Airbus cockpits: OPTIONS > AUDIO > COCKPIT ALARMS (`BOEING`, `AIRBUS`
or `OFF`), with an ALARM VOLUME of their own. Changing a row plays a sample.
The multirotors have none. Only the most urgent one is heard, in this order:

| Reason | Boeing | Airbus |
|---|---|---|
| the wing stalls | stick shaker | cricket, "stall, stall" |
| hitting the ground in about half a second | whoop whoop, "pull up" | "pull up, pull up" |
| a slope or cliff ahead | "terrain, terrain" | same |
| sinking too fast for the height | "sink rate, sink rate" | same |
| 12 % above the top speed in level flight | clacker | repeating chime |
| battery empty; damaged by a crash (once) | fire bell | repeating chime |
| steep bank, sinking, nobody turning or rolling | "bank angle, bank angle" | same |
| height lost again right after a launch (not on a course) | "don't sink, don't sink" | same |
| landing: 5, 4, 3, 2 and 1 m above the ground | "fifty" to "ten" | same, with "retard" |
| return to home switched off | wailer | cavalry charge |
| battery below 12 %, below 5 % | four beeps | single chime |

The ground warnings look along the flight path, not at the height: fast and low
between the gates is fine, too steep a dive is not. They know the ground, water
and the blocks of Block World, but not buildings, trees or gates.

Nothing in `assets/alarms` is a recording of a cockpit or comes from another
program. `tools/alarm_sounds.py` computes the rattles, bells, chimes and tones
and has the words spoken by two open [Piper](https://github.com/OHF-Voice/piper1-gpl)
voices, then sent through a small loudspeaker: `en_US-norman-medium` (public
domain; trained from scratch on public domain LibriVox readings) and
`en_US-joe-medium` (CC0 data and a CC0 base voice). Boeing and Airbus are
trademarks of their owners, who have nothing to do with this game.

### Screenshots, video and replay

| Action | Key | Saved to |
|---|---|---|
| Screenshot | `F12` | `data/screenshots` |
| Start or stop recording | `F9` | `data/videos` |
| Save the last moments | `F10` | `data/replays` |

Set your own keys or pad buttons in the key binding settings; only the
guns have a pad button at first. `F10` needs INSTANT REPLAY switched on in VIDEO SETTINGS. It is
off by default because it keeps recording while you fly. Videos are AVI files,
or MP4 if `ffmpeg` is installed, and have no sound.

## Dev hooks (env)

- `TRYP_DEMO=1` — gate-steering autopilot flies the whole course.
- `TRYP_SHOT=<path>` + `TRYP_SHOT_FRAME=<n>` — capture frame n to png.
- `TRYP_SHOT_ON_FINISH=<path>` — capture the finish frame.
- `TRYP_WARP=<s>` — force finished with race_t = s (medal ladder checks).
- `TRYP_GATESHOT=<i>` — park in front of gate i for shape verification.
- `TRYP_NOVSYNC=1` — never wait for the screen, whatever VSYNC says.
- `TRYP_SINGLE_THREAD=1` — no separate render thread (Linux/X11 uses one).
- `TRYP_CHASE=1` — chase cam. `TRYP_TUNING=<path>` — tuning.json override.
- `TRYP_OLD_MAPS=1` — maps that were made anew as they were before, to compare; those still kept are in `data/worlds_old.json` (none at present).
- `TRYP_WIDX=<n>` — start on world n. `TRYP_AUTOSTART=1` — skip the menu.
- `TRYP_MAP=<file.bosco>` — fly this map, with `TRYP_EDIT=1` in the editor;
  `TRYP_MAP=create` — the page for a new map.
- `TRYP_CLASS=<n>` — fly aircraft n (9 to 13 are the wings).
- `TRYP_WATER_DROP=<tick>` — drop the drone into the deepest water of the map.
- `TRYP_BOOM=<type>[,<count>[,<x>,<z>]]` — a full Kamikaze explosion at tick
  `TRYP_BLAST_AT=<tick>`, `x` and `z` metres from the pad (0,-40), several of
  them 14 m apart. Types are 0 to 8 in the order of the table above, 255 is
  RANDOM. `TRYP_BOOM_SIZE=<0..3>` and `TRYP_BOOM_PARTS=<0..3>` replace the
  size and particle settings. The menu page is `TRYP_TAB=4 TRYP_MENUSUB=19`.
- `tools/render_maps.sh [world...]` — take the pictures of the maps in the menus,
  `assets/previews/<world>.jpg`; a new map gets a line with its view in there.
- `tools/render_drones.sh` — render every aircraft to `docs/drones` (needs Xvfb
  and an up-to-date release build). The models come from the build123d scripts
  in `tools/cad`.

## Fidelity sources

- Course = the real QuarryMaster route (26 gates: Square19..26,31,
  Checkpoint9,32,Tower_7x6_TRYP,27,4×NewCheckpointSquare,Gate5x5,NCS,29×2,
  NewCheckpointTriangle,3×NCS,End) from `DA_QuarryValley_QuarryMaster.uasset`.
  Gate shapes (square/circle/triangle/tower/door/end) per BP type.
- HUD element set from `WB_DefaultGameOverlay` / `WB_AnalogGameOverlay`:
  telemetry (ALT/SPD/BAT/WIND/ANG/V-per-cell/A/RPM/ARMED), compass tape,
  horizon + pitch ladder, stick preview, MODE/PROFILE lines, results ladder
  (six EQuestRaceLevel ranks; thresholds 6.9/7.5/8.7/10.0/16.7/21.2 s from
  `DA_QuarryValley_SimpleLine` offsets 1124-1144).
- Sounds: real PCM16 waves from pakchunk100 (`RaceSounds/*`, `SFX_UI_*`,
  `TRYP_FPV_RaceSounds_NewMedal`), decoded stereo→mono. NOTE: several of
  these say MS-ADPCM in the fmt tag but are really PCM16 — ADPCM decode pins
  at -32768, that's the tell.
- Terrain/cliff/grass/banner art: real Megascans + TRYP textures through the
  BC3/DXT5 decoder in `/data/agent-home/tools/tex/toRGBA.mjs`.
- Battery icon = `T_BatteryIcon.uasset` (2579 B): 64x64 BC4 in the last 2048
  bytes, F[531..2579); decoded to `assets/battery_icon.png` and drawn beside
  the BAT telemetry line. (Offset matters: the pixel data does not start at
  the texture-header t-offsets; F[531] is exact — anything earlier straddles
  block boundaries and renders as combs.)
- Race layer mirrors GM_Race: 3-2-1-GO countdown with real blips, ordered
  gate crossings, DisqualifySphere bounds, ghost recorder + best-time replay,
  4 s auto-restart, medal award on record only.

## Parked (with dead ends recorded in project memory)

- Exact per-checkpoint RelativeLocation/Rotation: name map of
  `subLevel_QuarryValley_Gameplay.umap` decoded far enough to identify
  records but not transforms. Package layout is UE5 "magic-at-EOF": the
  `C1 83 2A 9E` magic sits at end-4, names are packed NUL-less strings
  (blob at ~0x8c0..0x16bc) referenced by dictionary index — no (offset,len)
  table exists anywhere (u16/u32 offset probes all negative). Actor records
  are fixed 96 B: [u32 nlen][name+NUL][16 B guid][zeros][01 0c 41 03]
  [u32 pair 2k,2k+1][u32 id][u32 n][u32 n+1][u32 n+2][u32 m][zeros]
  (first record ~0x3892d, 105+ "Checkpoint" names). Only 3 real transforms
  exist in the file, as f64 pos/rot-deg/scale units at 0x3ff76
  (22.64,-24.23,-71.42 | 21.9,10.8,-62.9), 0x4004c (5.60,3.02,-61.09 |
  87.6,67.5,-85.1), 0x40122 (6.57,-6.57,-71.01 | 87.6,67.5,-85.1); the
  other ~116 actors' placement data is not plain f32/f64 (scanned: f32
  pos+quat+scale, f32 euler, f64 euler, f64 scale==1, u64/u32 export-offset
  runs, nested zlib and Oodle streams — all zero hits). A final f32 scan of
  the sublevel with bound 1e5 returns 196 records but they are all zero-pos
  stride-68 B units from 0x30698..0x32148 (per-component defaults), i.e.
  placement data is not in the static package at all. Course order IS
  real: `race301/DA_QuarryValley_*.uasset` hold ordered
  "PersistentLevel.<Class>_<n>" lists (QuarryMaster/TheTour/SimpleLine/
  LittleCorridor/TurnFactory). Course coords in the replica stay synthetic
  but follow the real sequence and basin extents.
- `QuarryValley.ubulk` (41.8 MB): PARTIALLY CRACKED — first 2 MB = 1024x1024
  fp16 landscape heightmap, now extracted and used (see Done since parking).
  Remainder is still a bundle of map texture bulks: smooth fp16 pockets at
  ~4.2, 6.2–6.7, 8.3–8.5, 15.9–21.8, 29.1–33.4, 41.4 MB with zero-filled
  pockets between; individual textures not yet identified. Parked beyond the
  heightmap. Pocket byte-survey (issue #3): ~15 MB = clean BC1 blocks,
  ~23.3 MB = BC4/BC5-like 8 B blocks, ~26 MB = mixed-magnitude floats (not a
  heightmap), ~39.3 MB = u16 pairs, head/5.8 MB = noise; no zlib signatures.
  Heterogeneous landscape/VT bundle, not a single texture.
- Real gate/frame/prop meshes from bulk data (vertex factory is opaque).
  `SM_Tryp_door_square_V2.ubulk` (371 852 B) has two data regions,
  0xa8c+307 200 and 0x4bc8c+61 440; neither decodes as f32, fp16, byte-swapped
  f32, or Oodle (oodle-wasm at every guessed size x 4 header skips), and the
  704 972 B uasset carries only name strings + `NavCollision_ChaosBodySetup`.
  `SG_RaceGhost.uasset` (1 489 B) has an empty GhostData array — no recorded
  route ships in the package either.
- Gate LOOKS closed via the material graph (not the vertex bulk):
  `MI_Shapes_Gates_V1.uasset` → `M_Master_FPV_Gate` references
  `T_Forme_Gates_V1_BC/E/N/ORM` plus the animated arrow overlay
  `T_ArrowsDoorSquareOuter/Inner` (MF_ArrowsAnim + BoundingBoxBased_0-1_UVW).
  Decoding `T_Forme_Gates_V1_BC.ubulk` (2048x1024 BC3, from a pakchunk98/99
  copy — the pakchunk100_s1 copy's blocks live in a missing segment ucas and
  oodle-throw, now skipped) shows the real gate atlas on a mustard ground:
  teal+white oval rings, teal teardrops, white/teal rounded rectangles, each
  with checkered flags and the TRYF logo. The replica's teal/checker gate
  textures match that palette; the raw vertex bulk stays opaque (entropy
  7.35, only tiny index-like pockets at 0x0 / 0x640 / 0x4ba80).

## Done since parking
- Analog VTX rework (user report): the glitch overlay was one thin rolling
  line; it is now a real 5.8 GHz analogue look - per-frame grain that
  thickens as the link degrades, a haze wash that lifts the blacks, rainbow
  fringed horizontal tear bands and a rolling sync stripe, plus momentary
  dropouts. Signal falls with distance from the pad, so the picture degrades
  towards the far end of the course and snaps back on the way home.


- Map fixes (user playtest): every world now spawns the drone on the ground
  (was y = 0.06, which sat inside hills on some maps and in mid-air over
  dips on others) at race start, on every restart and on crash-respawn;
  freestyle maps get a flattened spawn pad at the local high point so you
  spawn on open ground; the camera is clamped above the ground surface so
  the near plane can no longer clip through the floor and show the far side
  (the upside-down see-through). SanCarlo harbour rebuilt (dug basin, one
  water body, terraced houses, quay, casino, yachts), Paris /
  Fjordland and the shared city kit rebuilt with detailed buildings
  (facades, mansard roofs, window bands, shopfronts) instead of plain
  blocks, Fjordland gets an island dome plus a painted village, and trees
  no longer spawn underwater.
- Flight feel pass: static thrust-to-weight 2.8:1 -> 3.8:1 (WOT punch ~2.2 g
  net instead of ~1.5 g, hover still ~64% throttle), the pitch stall cue
  rebalanced so inverted flight holds like a real rate-mode quad, and ground
  friction made frame-rate independent so the landing slide is the same on
  60 Hz and 144 Hz screens. Probe tests pin all three.
- Original race/challenge/arm SFX: the game's own gate chime, better-time
  sting, arm/disarm and challenge start/win/lose stings, BINKA-decoded and
  RMS-normalised, now wired to gate crossings (with a better-time variant
  when you beat the ghost best), arming, DQ, challenge timer expiry and
  challenge finishes; the synth blips remain as fallback.

- Terrain realism (PR #165): every map heightfield now sums three value-noise octaves (167/71/33 m) on top of the old sine base, steep faces blend the ground tint into the cliff rock colour using the baked normals, and a per-vertex speckle breaks up the flat floor tint. Maps stopped reading as one big sine wave under a flat colour.
- Trick naming (issue #95): full rotations are tracked as world-frame
  quaternion deltas (Drone::euler clamps pitch to +-90 deg, so euler
  samples cannot see a loop past halfway). 360 about pitch names
  BACKFLIP/FRONTFLIP by sign, about roll AILERON ROLL, about yaw HATY;
  the name flashes at completion, the trick adds to the trick score, and
  a clean touchdown banks a 0.5 style bonus. TRYP_TRICK=1 ramps pitch
  for headless verification.
- Rebindable flight keys (issue #124): pitch/roll/yaw/throttle (both
  directions) and pause can be rebound from a KEY BINDINGS row in OPTIONS -
  the row opens a capture list of all nine bindings, ENTER starts capture of
  the selected row and the next key pressed is stored, ESC cancels. Bindings
  persist in options.json as a `keys` block (per-field serde defaults, so a
  partial object cannot reset the others; migrate_opts fills it from factory
  defaults on pre-#124 files). Flight decodes the bound keys per frame and
  pause honours the rebound key alongside Escape. PR #162.
- Sun glare (issue #81): when the view vector aligns with the palette sun,
  a radial halo is drawn at the sun's projected screen position plus ghost
  dots along the sun-to-centre line; unlit and additive, sized by FOV, faded
  off-axis, dimmed to a moon glare at night.
- Real-content map conversion (PR #154): `tools/rar-extract/mapinventory.mjs`
  lists every `Maps/<World>/` entry in all 51 paks; the persistent umaps hold
  each world's real static-mesh name table (AlpineRide alone names 545 SMs).
  Twelve worlds now place landmark kits built from those names - Alizol tank
  yard + warehouse, CementFactory silos + kiln stack, IronMine headframe + pit
  rim, Rudersdorf village + church,
  Forges furnaces + vault,
  MegaBando cages + stalls, ChinaRace arch bridge.
- Drifting cloud billboards (issue #80): a sparse layer of soft, unlit,
  alpha-blended billboards at altitude that drift with the WIND preset
  direction, wrap around the camera (parallax) and fade out between the
  camera and the sun. The puff texture is generated procedurally at boot;
  no new asset files.
- Per-gate splits vs the course target profile (issue #93): the finish
  screen now carries a SPLITS VS TARGET table next to the vs-best duel.
  Each gate's target time is derived from the gate geometry (cumulative
  straight-line distance at a 20 m/s racing pace), so the profile is pure
  geometry and even a first run gets per-gate green/red feedback.
- options.json schema migration (issue #123): an older-schema options
  file no longer silently loses every setting - load_opts fills the
  missing keys from one defaults table (opts_defaults), logs which keys
  were migrated, bumps the file to schema v2 and writes it back. Fresh
  boot defaults read from the same table, so the two cannot drift.
- Pause overlay OPTIONS row (issue #104): the pause screen now carries a
  real OPTIONS row - clicking it or pressing O opens the OPTIONS tab with
  the pause held; ESC back out of the menu lands on the pause overlay
  again. Options were main-menu-only before.
- Pitch-axis stall (issue #91): acro pitch rate now carries a stall term -
  past roughly 70 deg of nose-up the airspeed feel bleeds off (authority
  bled, nose drops with the stick centred) unless the pilot keeps feeding
  pitch, so loops have to be flown, not spun. Level flight is unchanged.
- Race/freestyle map split: the FREESTYLE row and SELECT TRYP MAP now open
  two separate map lists (FREE_WORLDS = the four spot maps plus the
  real-location worlds; everything else races). Picking a freestyle world
  flies straight into a freestyle session; race entry points (QUICK RACE,
  RANKED, QUICK TRYP, row defaults) stay on the racing side.
- Real-location signatures on the freestyle side: each freestyle world
  carries one recognisable landmark on top of its family kit - Paris
  Eiffel Tower, SanCarlo harbour with yachts and
  casino, WinterMood ski jump, DesertLostTemple ruined colonnade.
- Horizon rings are per-world now: every map used to end in the same
  96 m cliff step. build_terrain picks a ring profile per world family -
  cities a low haze rim, deserts smooth dunes, stadium a smooth bowl,
  pits/mesa worlds stepped plateaus, alpine and Fjordland tall spires -
  and freestyle sessions set Palette.open so the terrain is an open
  playground instead of a flat race-corridor ribbon (PR #145).
- Fjordland: new freestyle-only map. Sea slab around the island (deep
  pits flood into inlets), steep dark-rock fjord walls, green grass,
  shore-side boathouse and boats; listed on the freestyle side only.
- Ground collision follows the heightfield: the ground-contact and
  ground-effect code used to clamp terrain height at 0.0, so pits, ravines
  and valley floors had an invisible floor at spawn height. All four
  sites now use the raw heightfield height (PR #146).
- Freestyle maps are built out like the original: a winding line of 12
  fly-through structures (walls with door holes, arches, square rings,
  tunnels, slalom pylons, ruined window walls) plus scattered clusters
  per world, all collidable AABBs with 2.5-5 m gaps sized for the drone
  (PR #150).
- Freestyle is timer- and DQ-free: the 3-2-1 countdown, the race-clock hold
  and the DisqualifySphere valley box only apply to racing sessions.
  Freestyle restarts (R, auto-restart, post-DQ) go live immediately and
  flying anywhere over the open terrain is legal (PR #148).
- Crash stack rebalanced (issue #76): the BINKA-decoded impacts are
  RMS-0.5 hits, so the one-shot volumes dropped (thud 0.8->0.45, crash
  0.9->0.5, camera transient 0.8->0.4, spool-down 0.7->0.35).
- Noise-floor audit, second half of #76: the PR #75 BINKA re-decode had
  wiped the earlier offline wav shaping (#60's prop band-shaping,
  #73's music de-hiss). Both restored, and the five speed-band wind
  loops (never shaped; 8-12 kHz fizz), the four crash-stack impacts and
  the UI ratchet click got gentle lowpasses (LP 6.5 kHz x2 music/wind,
  LP 10 kHz x2 impacts; prop keeps its HP180 + LP5k x2 + LP8k recipe).
  Every file keeps its pre-shape RMS level; peaks stay under 0 dBFS.
  Measured on the decodes: the static is mostly the camera-break
  transient (4-8 kHz + 8-24 kHz dominant) and the wind bands' HF fizz;
  the prop wash and music decodes are already dark. Synth layers
  audited clean: make_prop's noise is band-limited 300 Hz-4 kHz under a
  tone-dominant stack, make_wind is a 60-700 Hz band and only runs as
  the fallback when the original bands are missing.
- Music ducking (issue #116): the music bed dips ~6 dB for 1.5 s after a
  crash or the finish flag so the one-shot stack and the finish sting read
  clearly, then ramps back up over 0.35 s (0.08 s attack). Triggered at
  the crash-stack and the finish-transition sites; PR #130.
- Impact panning (issue #115): the crash stack now localises - the thud,
  crash and camera-break one-shots load as five pre-panned stereo variants
  each (L80/L40/C/R40/R80, equal-power), generated offline from the
  original decodes, and the game picks the slot by the hit normal
  projected on the drone's right axis. macroquad has no pan parameter, so
  the variants are the only way; a missing set falls back to the synth
  hit as before. PR #132.
- Gate chime pitch by combo streak (issue #118): chaining gates without a
  crash raises the gate blip's pitch - base for streaks 0-1, +2 semitones
  for 2-3, +4 semitones from 4 up - via three pre-generated pitch variants
  resampled offline from the base blip (macroquad has no pitch API, same
  trick as the #115 pan variants). A crash, a restart or the finish resets
  the streak; a missing raised slot falls back to the base blip. PR #134.
- UI click variation (issue #117): hover and confirm no longer repeat one
  identical sample - two more short synth variants (ui_click_b/c.wav, 44.1
  kHz mono, sine-envelope blips at different partials) join each event's
  pool and a small clock-seeded LCG picks a slot uniformly at random per
  event; the originals (ui_ratchet01, ui_click) stay in the pools. PR #136.

- Start-gate trigger (#23): the match is held until the drone crosses gate 0
  (the only gate checked while held; crossing latches the clock, HUD shows
  CROSS THE START GATE). `on_pad` pins the drone to the pad until GO. Course
  lines now start at x 0 so the start gate sits straight ahead of the spawn on
  every world. `TRYP_COUNT0=1` skips the hold for headless shots. PR #53.
- Asset provenance neutralised: the UI dig artifacts were raw UE exports with
  UE names and `/Game/...` path dictionaries; renamed to `assets/ui/*.bin` and
  the embedded path strings scrubbed in place (same length, binaries stay
  byte-valid). PR #48.
- Freestyle + real menu rows: every world's course list leads with
  FREESTYLE (free flight, no gates/countdown, trick score from attitude
  change, 0-gate finish guard); SOLO tab gained FREESTYLE; RANKED is the
  ghost-duel label; QUICK TRYP randomises; LAST TRYP replays; HOME/MULTI
  info screens and a JOIN SESSION ghost-duel list replaced rows that only
  launched races; CREATION tab is a track editor (gate shapes, target time,
  test fly) persisted to custom_course.json. PR #47.
- Map porting (per-world real terrain): the fp16-plane heightmap extractor
  (`tools/rar-extract/heightmap.mjs`, validated against the quarry plane) now
  feeds ChinaRace (L_HuiyangSCE ubulk, 512x512 at offset 720896) from
  `data/chinacourse_height.f32`; `real_height` generalised to
  `sample_height(grid, w, x, sz)` and `Palette.height` selects the plane.
  IronMine / MegaBando / CementFactory ubulks scanned
  dead (no smooth fp16 plane: rowdiff 0.00, p8 = p80 = 0) and stay procedural. Both worlds verified in shotbox with their own hill
  silhouettes.
- Per-world ground surfaces: every world now renders a real BaseColor
  surface decoded from the game's own bulks (toRGBA bc3/bc1 → 512² PNGs in
  `assets/ground_<world>.png`, mapped by `GROUND_TEX` in main.rs; WinterMood
  keeps `snow_road`). `load_ground` loads the one of the current world.
- INVERT PITCH is on by default and flips the AIRFRAME response only: the
  stick overlay keeps drawing the physical stick direction, so the overlay
  never shows a stick moving opposite to the hands.
- Round-18: the AXIS CHECK (up/right) phase is back, as the original's
  `GUI__Common_NewScreens_W_InputsCalibration` shuffle (`Input_ShuffleRound`,
  `Input_ToUP`, arrow-pointer widget): connect → an arrow points UP then
  RIGHT on each stick in turn, follow it; the check watches all 8 axes, the
  first movement past 20% of full scale from rest latches that axis + sign
  for the prompt, re-arms at rest (a held stick cannot race through the
  remaining prompts), and it advances on its own like the original. DONE /
  ENTER skips the rest. The discovery is saved (`PadCal` ver 3: `ax`/`sgn`
  per channel via `cal_axes_sgn`) so a mis-wired pad flies with its REAL
  axes; undetected sticks fall back to the fixed per-kind table. The bars
  screen (W_Calibration port) is unchanged and now phase 3.
- Round-17: calibration system deleted and rebuilt from the original's
  ground-truth assets (GUI__Common_Dialogs_W_Calibration + IMC_Player in
  pakchunk100). The user's symptoms (right stick half-dead, left stick Y
  inverted) came from the assignment machinery, so it is gone: channels are
  bound to physical axes by ONE fixed table per controller kind
  (`chan_axes`: gamepad pitch/roll/yaw/thr = axes 3/2/0/1, radio 3/0/1/2),
  exactly like the original's getLeft/RightHorizontal/VerticalStickValue
  getters; per-channel signs (`chan_sign`: roll +1, the rest -1 for Linux
  js_event Y-up and the replica's yaw convention) are folded in at
  normalisation. Saved files are ver 2 - `controller.json` from older
  builds is discarded and the user recalibrates. Phases are now just
  1=CONNECT and 2=the bar screen; CONFIRM/ENTER writes
  `controller.json` with per-channel min/max (the original's
  PitchMin/Max…TrottleMin/Max fields) and returns to the menu.
- Round-16 playtest residuals, three fixes: (a) the calibration bar panels
  now rewire mis-wired sticks - per-axis travel from rest (`cal_act`) is
  tracked and if either of a panel's default axes stays silent the panel
  pair is replaced by the most active axes of the same candidate pool
  (gamepad left {0,1,4,5}, right {2,3,6,7}; radio {0..3}), so a pad whose
  right stick sits on unexpected axes calibrates and flies correctly;
  (b) the propeller loop mix went noise-forward (hiss 0.55→0.80, blade-pass
  tones 0.34→0.16, AM depth 0.15→0.06) because the tonal partials were the
  "ringing" heard whenever the throttle moved; (c) `TRYP_DBGAXES=1` prints
  raw + normalised stick readings once a second so a misbehaving pad can be
  reported with exact numbers. Verified: headless render byte-identical to
  the round-15 shot (no pad in the sandbox, so the default pair path).
- Original calibration ported exactly: `GUI__Common_Dialogs_W_Calibration`
  (pakchunk100) is one dialog - "Move your axes in the corners until all the
  bars are full.", a LEFT/RIGHT stick panel each with horizontal + vertical
  coverage bars, a LIMIT THROTTLE checkbox ("* THROTTLE 0 AT MIDDLE is
  activated"), CANCEL and SB_Button_Confirm. The replica's phases 2-5 (axis
  check prompts, per-stick sweeps, other-controls walk, timers/DONE buttons)
  are replaced by that single screen; CONFIRM/ENTER goes to the channel-mapping
  screen, which saves `controller.json`. No prompts, no time limit.
- Motor audio rebuilt as one noise-based propeller loop (`make_prop`):
  band-shaped noise (300 Hz-4 kHz one-poles, run twice over periodic noise so
  the seam has no click) plus whole-cycle-quantized blade-pass tones
  (360/720/1080 Hz), 6 Hz blade AM and a 128 Hz rumble in a 4 s loop. The old
  four-sine-bin crossfade beat audibly whenever the throttle moved - the
  "ringing" report. The original's propeller recordings
  (`SoundWaves/Propellers/Prop_5p_4k.ubulk`, UE5 "SEEK" magic container:
  u32 BE block count at offset 8, u16 BE size table at 16, audio bytes from
  180) are decoded: the payload is plain IMA-ADPCM, 48 kHz mono, decoded
  continuously with a 100 ms equal-power loop-seam crossfade because the
  first (IMA) decode was static; the real BINKA decode is a 4000 RPM prop
  recording whose blade-pass fundamental sits near 333 Hz (measured zero-
  crossing 336/s) - the old "94% of energy above 6 kHz" reading was a decode
  artifact. Result `assets/orig/prop_5p4k.wav` (29.5 s);
  `main.rs` loads it for the motor loop and falls back to `make_prop` when
  the file is missing.
- Motor synth is tone-dominant (PR #62): a real quad is not white noise, so
  `make_prop` now builds a blade-pass fundamental + 6-harmonic stack with
  detune pairs (slow beating), blade-rate chop, 3.1k/5.2k motor whine and a
  105 Hz rumble, with the noise wash demoted to 0.22 and soft saturation
  (`m/(1+0.25m^2)`) instead of a hard clamp - clipping the old mix added
  buzzy near-Nyquist harmonics that read as "choppy". Measured spectrum:
  67% of energy in 150-800 Hz. The decoded recording sits under it at 0.35x
  as an air layer only.
- **Every original wav is a UE5 BINKA decode, not IMA-ADPCM** (PR #74): the
  first pass assumed IMA and produced static for everything (the "static not
  music" report). The real container is Bink Audio: the `.uasset` carries a
  28-byte `ABEU` header (version/channels/rate/samples at +4/+5/+8/+12,
  flags=1, seek_entries u16 at +24 = 0 here), and the `.ubulk` is a standalone
  `SEEK` chunk (`0x4B454553`, s32 entries at +0x0b, 2-byte-per-entry seek
  table at +0x0f) followed by `0x9999`-synced packets (u16 size in the high
  half of the sync word; size 0xFFFF = trimmed block with u16 size + u16
  sample count). Decoder: vgmstream's reverse-engineered `binka_dec.c` +
  `binka_transform.c` compiled standalone (`/data/agent-home/tools/binkadec`,
  built in a debian gcc container because the sandbox `cc` is a link-only
  rust-lld driver) behind a small `driver.c` CLI; `binka_decode` outputs
  PCM-scale floats (~+-32768), so do NOT renormalise by 32767. Wind bands are
  96 kHz stereo (decimated to 24 kHz mono, 20 s, RMS 0.35); impacts 48 kHz;
  music 44.1 kHz stereo 64 s. Levels re-normalised by RMS per family.
- Real winter ground: `T_Snow_road_1_BaseColor.ubulk` (2048x1024 BC3 chain,
  `Assets/Snow_set_1/Textures/Snow_road_1/`, pakchunk103-Windows.ucas pulled
  out of TRYP_FPV.rar with node-unrar-js) decoded with the fixed toRGBA and
  shipped as `assets/snow_road.png`; the snow world's ground now uses it
  (snow with tire tracks, verified in shotbox). The old brightened-quarry
  `grass_snow.png` remains as cliff fallback source.
- Real quarry door texture: `T_SM_Obstacles2_BaseColor.ubulk`
  (1024x512 BC3, `Maps/QuarryValley/Meshes/MultiGP_Door/`) decodes to blue
  barrier panels on white — matches the door-gate look already in the
  replica; left as reference only.
- WinterMood world bundles: `WinterMood.umap` (425 MB) is the packed-name
  dictionary (PAINT_Snow1..4_LayerInfo, AUTOLAYER, M_LandMatWinterMood_Inst,
  Megascans Snow_Road_uexmcaer 8K); `WinterMood.ubulk` (915 MB, 14641 oodle
  blocks) is a high-entropy texture/weight bundle — 1 MB-window scan shows
  2-24% zero bytes and 256 distinct bytes nearly everywhere, no contiguous
  smooth heightmap region (same verdict as QuarryValley.ubulk).
- Extraction toolchain: node-unrar-js `createExtractorFromFile({filepath,
  targetPath})` + `extract({files:[member]})` writes members to disk (no
  in-memory buffer — that API is createExtractorFromData only);
  tools/rar-extract/extract-pat.mjs now preallocates block output (V8 spread
  limit kills `push(...65536)`).

- Rate profiles: `DT_RatesProfiless.uasset` stores two numeric rows
  `[1.0, 0.3, a, b, c] x3` (expo 0.3 + rate triple; the replica already
  applied expo 0.3 in `shape()`). The 1.75/1.7625/1.45 and 1.875/1.825/1.45
  triples are now the per-axis MEDIUM/FAST multipliers in
  `RATE_PROFILE_MULT` (axis order [roll, pitch, yaw] assumed; row-to-name
  assignment chosen so FAST >= MEDIUM). Profile names were already anchored
  from the same asset.

- Mipmaps: upstream macroquad 0.4.16 hardcodes `MipmapFilterMode::None`, so no
  texture ever got a mip chain. Vendored it at `vendor-mq/` (Cargo.toml path
  dep) with one added method, `Texture2D::set_trilinear_mipmaps()` (sets min
  filter LINEAR_MIPMAP_LINEAR + glGenerateMipmap via the private
  `get_quad_context()`), applied to grass/end/door/big/cliff (+ the snow
  variants below) at load. Verified in shotbox: distance aliasing gone,
  HUD icon still crisp.

- World scale: the replica world was a ~700 m synthetic basin; the real
  QuarryValley foliage table spans ~2000 x 2000 m and -133..+182 m.
  `build_terrain()` now bakes a 2 km heightfield (flat race corridor ribbon
  following the gate polyline, undulating pit floor, per-angle cliff step at
  r 430-640, plateau hills to +180 m) and splits triangles into grass/cliff
  meshes by slope. The old flat tile planes and 32-quad cliff ring are gone.

- Worlds + courses: `data/worlds.json` (generated by
  `/data/agent-home/tools/rar-extract/gen-worlds.mjs` from every pak utoc:
  `Datas/(Race|Cinematic)/<World>/DA_*` names) feeds a "SELECT TRYP MAP" menu:
  21 worlds, per-world course lists from the real DA names, per-world
  palette + FNV course seed, procedural gate polyline per world. Verified
  headless via TRYP_MENUSUB/TRYP_WIDX/TRYP_AUTOSTART shotbox env hooks.

- Snow worlds (WinterMood): macroquad clamps mesh vertex colors to 1.0
  (u8-normalized attribute), so tints >1.0 are wasted — a pale sky-grey floor
  at best. Fix is texture-side: `assets/grass_snow.png` / `cliff_snow.png`
  (darkness-compressed copies of grass/cliff_wall, `/tmp/snowtex.mjs`),
  selected via `Palette::snow`. Verified in shotbox: reads as a snowfield.

- Real QuarryValley terrain: `QuarryValley.ubulk` offset 0 is a 1024x1024
  fp16 landscape heightmap (width proven by a row-difference test: 1024 scores
  35.7 vs 51+ for every other candidate width; 3x3 median filter drops
  garbage specks; p8..p80 clamped into -30..+80 m). Extracted to
  `data/quarry_height.f32` (4 MB, include_bytes!) and sampled bilinearly in
  `build_terrain()` for the QuarryValley world (`Palette::real`); the cliff
  step and plateau ring still come from the procedural terms. Verified in
  shotbox: eroded spurs/gullies on the basin sides, flat corridor intact.

- Shotbox hardening: compose sources `/out/env.sh` (TRYP_* dev hooks), waits
  for the X socket, removes a stale `/tmp/.X99-lock`, and retries the game up
  to 5x on `XOpenDisplay() failed!` (flaky miniquad 0.4.11 linux_x11 race);
  game log at `/out/game.log`. Compose `command:` shell vars need `$$` —
  docker-compose interpolates bare `$i`/`$n` to empty and dash then chokes
  (`[: -ge: unexpected operator`). `TRYP_SHOT` is the OUTPUT PATH (no
  extension => image-rs `Format(Unknown)` panic at vendor-mq/src/texture.rs:336).

- Drawcall capacity (the long-standing "heightfield invisible from above"
  bug): macroquad clamps every `geometry()` call to `draw_call_vertex_capacity`
  (default 10000) and `draw_call_index_capacity` (default 5000) and only warns
  on the clamp (vendor-mq/src/quad_gl.rs geometry()). The 25921-vertex /
  283056-index terrain silently lost everything past index 5000. `conf()` now
  sets 65536 / 524288. Any future big mesh needs this in mind.

- DT_DronesConfig dig (8 preset blocks, ~5007 B each): the physics floats are
  byte-identical across all 8 presets (aligned by the 22.2 V anchor, 111/111
  values equal); only the preset name strings differ: Freestyle 5" (x4),
  CineFree 5", Long range 7", Racer 5". Confirmed anchor: 22.2 = 6S pack
  nominal, matching the replica's `volts = (...)/22.2` divisor and the
  19.2..25.2 V OCV range (6S). Everything else (141.05, 1500, 1350, 2000,
  0.065/0.035/0.04, 1.9, 89090/89210, 32.25/47.22 ...) has no offset->property
  table in the package (FNames are dictionary-indexed, names[] empty), so no
  further mapping is provable; candidate list kept in tuning.json.

- Desert sky: `palette_for("DesertLostTemple")` sky was overcast grey
  [0.62,0.62,0.62]; now warm haze [0.80,0.72,0.58] to match the tan floor.
- Final world-verification sweep (shotbox, TRYP_AUTOSTART): QuarryValley
  (dusty basin + real heightmap), AlpineRide (green), DesertLostTemple (tan
  + hazy sky), WinterMood (snow_road ground), SanCarlo, IronMine, Paris all
  render correct palette, HUD, gates and course subtitle. No crashes.

- Flight/terrain/audio fixes after first real playtest (user report):
  - Default flight mode is ACRO now (the original ships in acro; V still
    toggles angle). HUD `MODE ACRO` at boot.
  - Gate line and terrain corridor shared different seeds (gates
    `build_gates(0.0, true)` / `course_seed(world, course)` vs terrain
    `pal.seed = course_seed(world, "")`), so the flat corridor ribbon missed
    the gate meander and the map read as unlevel. One seed everywhere
    (`cur_pal.seed`) plus a 60 m blend from the spawn pad into the first
    gate's meander.
  - Motor audio: the four seamless loops used to start at boot; starting
    them on first arm/spool (racing or throttle > 0.05) removes the loop
    stutter at device open and keeps the menu silent like the original.
  - Radio overlay: both sticks now drawn as two crosshair boxes centred at
    the bottom (left = throttle+yaw, right = pitch+roll); previously a single
    pitch/roll box plus a throttle bar sat bottom-right.
  - Motor loop WAVs lengthened 0.5 s -> 4 s: device resamplers leave a
    one-sample phase jump at each loop rewind; on a 0.5 s loop that tick was
    audible ~2x/s.
  - quad-snd vendored at `vendor-qnds/` (`[patch.crates-io]` in Cargo.toml):
    the ALSA audio thread dropped the pending 4096-frame buffer on EPIPE,
    so every underrun became a ~90 ms silence gap — heard as the motor
    cutting out or restarting mid-flight. The write loop now retries until
    the buffer is accepted (EPIPE/EAGAIN recover + re-write, other errors
    logged once).
- OPTIONS tab is now live: seven cycle-able rows (AUDIO VOLUME, EXPO, RATE
  PROFILE, WIND, STICKS OVERLAY, INVERT PITCH, FIELD OF VIEW). A/D or click
  cycles the selected row, W/S picks, Tab switches tabs. Rates/wind share
  state with the in-flight X/B keys; volume scales every play_sound call and
  the motor bank; expo feeds shape(); FOV feeds the FPV camera.
- Acro rotation no longer clamped to +-180 deg on pitch/roll (the old clamp
  made loops stop mid-flip); rates integrate through sin/cos so pitch, roll
  and yaw all spin forever like a real gyro.
- Control-sign audit: the flight/camera model is self-consistent (+roll =
  bank right, +pitch = nose up, +yaw = turn LEFT because fwd = -(sin,cos)
  yaw), so only the yaw key/pad wiring was backwards vs. player expectation;
  yaw is now negated at the input stage (keys and gamepad), roll/pitch left
  alone. The demo autopilot sets stick values directly in the body frame and
  is unaffected. Keyboard axes are scaled by KBD_SENS = 0.3 because binary
  keys at rate-profile speeds are uncontrollable; gamepads keep full rate.
  Motor bank fades in over ~0.3 s on arm (motor_fade) so spool is not a click.
- ESC pause menu: ESC in flight pauses (dim overlay + PAUSED + hint line);
  the countdown and the sim step (drone.update) are gated on !paused, R does
  a clean restart (countdown/cd_prev/was_finished reset), Q bails to the main
  menu. Shotbox gotcha learned while verifying it: get_screen_data() must run
  after every draw call of the frame - the first pause screenshot came out
  without the overlay because the capture sat above the overlay block.
- Background music stand-in: 12 s synthesized ambient pad loop (Am-F-C-G,
  chords crossfaded, all partials whole-cycle-quantized so the loop closes
  seamlessly - same trick as the motor wavs). Looped at volume 0 at boot and
  raised per frame to 0.22 * master; the OPTIONS tab gained a MUSIC ON/OFF
  row (index 7). The idle motor hum base was dropped 0.2 -> 0.12 of thr so
  spool idle stops dominating the mix before you fly.
- Audio diagnostics: every one-shot sound now logs ("snd: countdown N",
  "snd: GO", "snd: motors arm"; gate blips already log "gate N t=") so an
  unexpected beep/hum report can be pinned to a source from game.log.
- Spawn beep fix: the gate-crossing test flips on `prev[i] <= 0.0 && s > 0.0`,
  and prev defaulted to 0.0, so frame one of every race read as "crossed" and
  fired a false gate chime - audible right when the first throttle input
  lands. prev is now seeded with the true signed side of each gate when the
  race starts. The gate blip itself was also replaced: soft two-tone chime
  (1318.5/1760 Hz) under a raised-cosine envelope. WAV lesson while doing it:
  the RIFF byte-rate field must be sample_rate * block_align (22050*2 = 44100
  for mono-16-bit); writing 22050 there makes audrey fail with
  UnsupportedFormat and the game panics at load, before any frame renders.
- Sound jitter + controller fixes (playtest round 3):
  * the menu hover blip (ui_swap) fired on every row boundary crossed, so
    sweeping the mouse machine-gunned it - it is now rate-limited to one blip
    per 0.25 s (hover_cd);
  * the motor bank's crossfade weights react to per-frame dt and rpm noise,
    which audibly jittered the spool - each bin's volume now low-passes at
    ~25 Hz (motor_vol_sm) before set_sound_volume;
  * gamepad: the js thread only ever opened /dev/input/js0 and divided raw
    axis units by 32767, so a pad on js1 or one whose joydev range tops out
    at 255/1024 read as dead. It now scans js0..js3, logs which node it
    listens on, auto-calibrates each axis to the largest deflection seen,
    and the Mode-2 signs are corrected: throttle = -stickY (stick up =
    throttle), pitch = -stickY (stick up = nose-up). Roll/yaw signs were
    already right.
- Controller calibration (playtest round 4): first run (no controller.json)
  opens a CONNECT CONTROLLER screen - GAME CONTROLLER / FPV RADIO CONTROLLER /
  SKIP, like the original - then a 6 s "move both sticks in full circles"
  sweep, a 4 s "move throttle stick and triggers" sweep collecting per-axis
  min/max from the raw jsdev stream, then a channel-mapping screen
  (PITCH/ROLL/YAW/THROTTLE rows: W/S row, A/D axis, T invert, ENTER saves
  controller.json and loads it live). The js thread now publishes RAW i16
  units (PAD_RAW) instead of pre-normalized floats; norm_axis() divides by
  the saved center/half-span, falling back to observed-max before any
  calibration. OPTIONS gained a CALIBRATE row to re-run the flow. Hover
  sound no longer uses the shipped ui_swap.wav (reads as a whoosh) - it is a
  synthesized 90 ms two-partial blip (synth_blip).
- Calibration UX round 5: the sweeps now show a controller glyph - two stick
  circles with live dots (gamepad: L=axes 0/1, R=2/3; radio Mode 2: R=0/1,
  L=2/3) plus trigger slots - so it is visible which stick moves which axis,
  and a per-axis coverage checklist (travel from the sweep-start rest point
  relative to the group's largest travel) showing what is left to cover; a
  step auto-advances once every axis in it is >=95% covered, or ENTER skips.
  TRYP_CALPH / TRYP_CALKIND env hooks jump into a phase for headless shots.
- Calibration copied from the original game's W_Calibration dialog
  (extracted from pakchunk100 as w_calib.bin): one stick at a time, exactly
  like the original — phase 2 sweeps the LEFT stick to all corners (big live
  stick circle + per-axis coverage bars), phase 3 the RIGHT stick, phase 4
  the mapping screen; axes per step are gamepad 0/1 then 2/3, radio Mode 2
  3/2 then 0/1. LIMIT THROTTLE checkbox (L; pins stick middle to zero instead
  of mapping whole travel, stored as PadCal.limit_thr with #[serde(default)]).
  A connected pad with no events yet reads as "move the sticks - no input
  yet" instead of "no controller detected" (the old gate on PAD_RAW.is_some()
  hid it until the first event). Source of truth: /data/agent-home/tryp-fpv/
  extracted/assets/w_calib.bin + imc_default.bin (extract-entry2.mjs, UTOC
  env var).
- Mouse: the hardware cursor was reported invisible on some setups, so the
  game hides it (show_mouse(false) at boot) and draws its own white arrow at
  mouse_position() on every screen the mouse is used on (menu, calibration,
  pause). Click/hover logic is unchanged — it never needed the OS cursor.
- CONNECT CONTROLLER screen now lists detected input devices (/dev/input/js0-3
  with their /sys/class/input/jsN/name labels) and takes the pick: W/S
  device, A/D type, ENTER connects. The js thread reads and merges EVERY
  live js node at once (see round 9), so the pick is only a preference.
- Round 9 (controller "works in the main game, not here"): the js reader
  used to open ONE node and block on it, so a pad whose events arrive on a
  different node, or plugged in after boot, was ignored. gamepad_thread()
  now uses poll() over every open /dev/input/js0..3 (200 ms timeout),
  drains all readable fds, and merges axis events from ALL nodes
  into PAD_RAW - selection is a preference, not a gate. A 500 ms rescan
  opens newly plugged nodes and drops unplugged ones (POLLHUP/POLLERR), so
  hotplug works. A connected pad with no events yet still reads as "move the
  sticks - no input yet".
- Round 9 calibration: the sweep time limit is gone. Each stick step ends
  on full coverage OR a DONE button (bottom-right, clickable) / ENTER - no
  countdown. cal_timer was removed entirely; the sweep draws the DONE button
  in place of the old "{n}s" text.
- Round 10 ("pressing A goes up, pressing B goes right"): the js reader
  filtered events on `typ == 1`, but per the kernel uapi (joystick.h)
  JS_EVENT_BUTTON=0x01 and JS_EVENT_AXIS=0x02 - so face BUTTONS were stored
  as axes and the sticks (typ==2) were never read at all. Fixed to
  `typ & 0x7f == 2` (0x80 = initial-state flag, accepted on open). This bug
  was present since the first js-reader implementation and explains every
  earlier "controller doesn't work" report. Also: norm_axis() now ignores a
  saved calibration whose axis span is <= 1 raw unit (button-era garbage)
  and falls back to the live PAD_MAX scaling instead of clamping to +-1.
- Round 11 ("add a way to recalibrate" + bad-manufacturing pre-check):
  the OPTIONS row is now labelled RECALIBRATE and BACKSPACE steps back one
  phase on any calibration screen. New phase 2 "AXIS CHECK - UP THEN RIGHT"
  runs before the corner sweep: sequential UP / RIGHT prompts per stick
  watch which physical axis actually moves and its sign, so pads with
  swapped or flipped axes are caught before corners are walked. The save
  folds the result into PadCal.sgn (per-axis sign, makes up/right read +1)
  and swaps the two map entries when the UP/RIGHT prompts hit the wrong
  pair; slots fed by a stick that never answered the check keep the old
  invert defaults. Phases renumbered: 1 connect, 2 check, 3/4 corners,
  5 mapping; TRYP_CALPH clamps to 5.
- Round 12 ("not recording all axes / inaccurate calibration / thrown into
  a race when calibration ends"):
  * the frame calibration ends no longer leaks its ENTER/click into the
    menu input (menu block also requires the frame not to have started
    inside calibration), so saving calibration stays in the menu instead
    of launching QUICK RACE.
  * every axis is min/max-recorded for the whole walk (phases 2-5), not
    only the corner-sweep phases, and a new phase 5 "MOVE EVERY OTHER
    CONTROL" walks triggers / d-pad / sliders with a span bar per axis.
  * the js thread asks the kernel for each axis' true range with ioctl
    EVIOCGABS at open (PAD_RANGE), so controls that emit nothing at rest
    (triggers) are known to exist, show in the axis list, are required by
    the walk, and save with the kernel range when never walked. Phases
    are now 1 connect, 2 check, 3/4 corners, 5 other controls, 6 mapping;
    TRYP_CALPH clamps to 6; TRYP_CALHOLD=1 pins phase 5 for screenshots.
  * sweep coverage is per-axis (deviation vs that axis' largest-ever /
    kernel-reported deflection) instead of relative to the stick's
    dominant axis, so pads with unequal stick ranges can reach the 95%
    green on both axes; the draw block uses the same formula.
- Round 13 ("left stick up measures up and left, right stick up does
  nothing"): the axis check watches ALL 8 axes instead of only the
  default-map pair for the stick being prompted, so pads whose sticks
  live on unusual js axes (right stick dead-axed) are still detected.
  Each detection records which axis moved: UP teaches that stick's
  vertical axis, RIGHT its horizontal one (stick_ax). The corner sweeps,
  their coverage bars and the mapping defaults then follow the discovered
  axes (right stick v/h = pitch/roll, left stick v/h = throttle/yaw),
  falling back to the old kind-based pairs when a stick was never
  checked. stick_ax resets wherever the chk state resets (BACKSPACE,
  connect, RECALIBRATE).
- Round 14 ("one move goes through all of them"): the check auto-advanced
  whenever the held stick satisfied the next prompt, so a single movement
  burned all four. Each prompt now ends only on its own DONE button (or
  ENTER); detection just records the axis live ("DETECTED axis N +/-").
  A step only trusts movement that starts from rest (chk_armed: all-axis
  deviation under 30% of the threshold re-arms it), so a stick held over
  from the previous prompt cannot record the wrong axis.
- Round 18 (full audit of src/main.rs, on top of rounds 16/17): verified headless with the
  TRYP_DEMO autopilot, which now flies all 26 QuarryMaster gates (finish
  109.5 s); before this round it crossed 0.
  * Gates stood edge-on to the course: `build_gates` computed the gate yaw
    as `atan2(n.z, n.x)` (arguments swapped) while everything else reads the
    normal as (sin yaw, cos yaw). Gate faces, banners and the crossing test
    all pointed sideways; TRYP_GATESHOT used the same wrong normal, so the
    shape shots still looked right. Now `atan2(n.x, n.z)`, with
    `Gate::{normal, side, side_of, half_width, height}` shared by the sim and
    the renderer.
  * Gate crossing: forward-only (flying back through no longer counts) and
    the window is the real opening (posts +-half width, bottom bar to top
    bar, +0.3/0.4 m margin) instead of a +-2.4 m box around the BOTTOM bar,
    which missed the upper half of tall gates. The detectors are seeded
    inside `Drone::update` during the countdown hold, so R, auto-restart
    and DQ restarts no longer risk a false crossing on the first frame.
  * Banners sit above the top bar (they covered the opening; the opaque
    END banner was a wall across the finish), gates get legs down to the
    terrain, pylons stand beside the gate instead of on the racing line,
    and the triangle gate is drawn as a triangle only.
  * Acro is now real body-rate acro: attitude is a quaternion and stick
    rates rotate about the BODY axes. The old Euler integration pitched
    about the horizon, so bank-and-pull could not turn the quad. The old
    "self-consistent" sign audit also missed that the camera built its up
    vector with +roll while the thrust used -roll: the view banked left
    while the quad slid right. Camera, thrust and chase model now share one
    attitude (`orient()`, `Drone::{fwd, up, euler, yaw}`). Angle mode
    extracts YXZ Euler, levels, and rebuilds the quaternion.
  * Keyboard throttle: S alone sent -1 into `powf(1.6)` = NaN, which froze
    the whole sim until R. Throttle is clamped to 0..1 in the sim, and W/S
    now move a held throttle position (0.8/s) like a non-centring radio
    stick; it resets to 0 on race start / R. (W = 100% / release = 0% made
    hovering impossible.)
  * `shape()` deadzone: `(a - DZ) / (1 - DZ).min(a)` divided by the
    deflection itself, so half stick read as ~90%. Now
    `(a - DZ) / (1 - DZ)`.
  * Gamepad: a spring-centred pad handed control back to the keyboard the
    moment every stick sat in the deadzone, dropping mid-stick throttle to
    0%. `PAD_LATCH` keeps the pad in control until a flight key is pressed.
    js nodes are opened O_NONBLOCK (the blocking drain loop parked the
    thread in read() after each batch, stalling other nodes, rescans and
    unplug detection). PAD_RANGE is now filled via JSIOCGAXES (joydev
    rescales every axis to +-32767); the old evdev EVIOCGABS ioctl is
    rejected by joydev, so it never filled.
  * Calibration (round 17 code kept as-is): only the save default changed -
    a never-walked channel saves as -range..+range (joydev axes are
    centred) instead of 0..range.
  * Performance: the 2 km terrain (26k vertices, 307k indices) and the
    boulder scatter were rebuilt and logged EVERY frame, plus per-frame
    `cam` and per-gate `dbg` log lines. Built once per race start now.
  * Terrain collision: the sim floor was a flat y = 0 under +80 m relief and
    +180 m cliffs, so the quad flew through hills. `Terrain::height()`
    samples the drawn heightfield (same triangle split); rocks, factory
    halls, silos and containers sit on it. draw_cube takes FULL extents:
    the halls were drawn half-size centred at h/2, floating.
  * No invisible x/z walls: the +-240 m clamp made the DisqualifySphere
    |x| > 430 test unreachable. The DQ timer also pauses with ESC.
  * Per-course seeds again (`course_seed(world, course)`): every course in a
    world had flown the identical meander. Ghost, best time and best medal
    reset when the course changes. QUICK RACE defaults to QuarryMaster
    (index 0 of QuarryValley's list is LittleCorridor). Gate chime no
    longer rings on every restart (only on forward progress).
  * Demo autopilot runs in angle mode (it commands attitudes; in the acro
    default it tumbled, ANG -5962) and aims at the middle of each opening.
  * HUD: V/A telemetry shows the sim's loaded pack voltage and draw (was an
    unloaded OCV and thr x 45), wind arrow bearing sign fixed, chase cam
    follows the heading level instead of diving under the quad, label typo
    QUARRYMSTER.
  * `cargo test` (link with the same libasound setup) runs 5 unit tests:
    deadzone curve, attitude sign conventions, body-relative acro, gate
    facing + forward-only crossing, and the NaN throttle case.
- Round 19 (startup hang, Arch/Wayland, real gamepad): no window ever
  appeared because the first frame self-deadlocked on the `CAL` mutex.
  In `sticks()` the channel closure ran
  `CAL.lock().unwrap().as_ref().map(..).unwrap_or_else(|| chan_axes(pad_kind()))`;
  the guard lives to the end of that expression, and with no
  controller.json yet (CAL = None) `unwrap_or_else` called `pad_kind()`,
  which locks CAL again. std Mutex is not re-entrant, so the main thread
  blocked forever before the first present (XWayland only maps a window
  once a frame is committed). It needs a live pad (PAD_RAW = Some), which
  is why headless/Xvfb never reproduced it. All CAL reads now go through
  `cal_now()` (copy, guard dropped immediately) and PAD_RAW is copied out
  before the stick block. Regression test:
  `pad_lock_tests::sticks_with_pad_and_no_calibration_does_not_deadlock`
  (times out at 3 s on the old code).
- Polish pass (rounds 20-22):
  * Menu overlay (8618942): pause -> Q opened the main menu with the sim
    gated off, so the quad froze mid-air with its motor droning. The menu
    is now an overlay like the original's: physics, wind and motor keep
    running; race clock, gate scoring, countdown and DQ are suspended
    (`Drone::update(.., race_live)`); keyboard flight keys are ignored
    while a menu is up (a gamepad keeps flying); ESC on the menu's top
    level returns to the live race. The ESC pause is the only real pause
    and ducks the motor smoothly. Motors are silent until armed (racing or
    throttle > 5%), so race starts begin quiet. `TRYP_MENU_AT=<tick>` opens
    the menu over a live race for headless checks.
  * Maps (925ec6c): `WorldKind` + `CourseProfile` per world - course
    family (classic sine / long sweep / chicane / climbing S), amplitude,
    gate spacing, gate height, corridor half-width, roughness, pit depth.
    Terrain corridor and gates share `CourseProfile::center_x`. Per-family
    box landmarks from `build_landmarks` (factory cluster is industrial
    only now). Screenshot check: Paris = building rows + brown tiered
    tower, tight chicane gates; Alpine = pines + chalet on rough green
    hills; Desert = two step pyramids + obelisks; the others = red
    barns, trees, a white wind turbine; QuarryValley = factory halls/silos/containers.
  * Controls: OPTIONS gained SENSITIVITY (50-150%, global multiplier on
    the rate profile) and PAD DEADZONE (0-15%, default 5%, applied after
    calibration, so flight still reads `c.ax`). Drift inside the deadzone
    no longer grabs control from the keyboard. Stick deflections are
    slew-limited (keyboard tau 90 ms, pad 20 ms); attitude integration is
    untouched, so flips still spin past 360. Menu rows are 38 px apart so
    the 11 OPTIONS rows scroll inside the screen.
  * HUD / race flow: next-gate marker (yellow diamond on the opening with
    its distance; an edge arrow when the gate is off-screen or behind),
    gate-pass popup "GATE n/N  +split s" for 1.3 s, BEST time line under
    TIME once a run finishes, NEW RECORD on the finish screen, and every
    HUD string drawn with a dark drop shadow (`hud_text`) so it reads over
    snow, sand and bright sky.
- Dust devils (issue #112): two or three rotating, tapering columns of
  stacked alpha quads wander the far desert floor, drifting with the WIND
  preset and wrapping inside the basin. The visibility law took two rounds
  of headless screenshots to get right: a `TRYP_DUSTPROBE=1` red column at
  80 m bisects the billboard pipeline from the fade law, the anchor band
  sits at 200-500 m with 14-34 m quads, and the near fade is
  `(dist-60)/120` so the band renders at full alpha. PR #169.

## Round 23 - ghost replay persisted (issue #6)

- `Ghost { course, time, s: Vec<[t, px,py,pz, qx,qy,qz,qw]> }`, one sample
  per `GHOST_DT` (1/30 s) of race time, so the replay does not depend on
  the frame rate the run was flown at. `Ghost::at(t)` lerps position and
  slerps attitude between the bracketing samples; a recorded sample
  replays bit-exact.
- A new best time writes `ghost_<World>_<Course>.json` next to
  controller.json/options.json (cwd first, then the exe dir, via
  `data_paths`). It is loaded at boot and on every course switch, so BEST
  and the ghost survive a restart. `ghost_*.json` is git-ignored.
  TRYP_WARP runs never write a file.
- The ghost is a translucent cyan quad (body, arms, motor pods, prop
  discs, alpha 0.55/0.35) oriented with the recorded attitude.
- `ghost_tests::ghost_replay_is_deterministic_over_60s`: 60 s of scripted
  flight at 120 Hz, recorded like the main loop; a second run produces the
  identical ghost, the JSON round trip is lossless, every sample replays
  exactly and every live frame replays within 5 cm / 1 deg.
- Headless check: a 86.76 s demo run saved 1949 samples; the next boot
  logged `ghost: loaded`, showed BEST 86.76, and the cyan ghost flew ahead
  through gate 4.

## Round 24 - ground texture tiling and filtering (issue #7)

- Bug: miniquad creates every texture with ClampToEdge, and the terrain
  and cliff UVs run far outside 0..1. So the ground was only ever textured
  inside the first 65 m repeat at x, z >= 0; everywhere else the sampler
  smeared edge texels into long streaks (and x < 0 was a single clamped
  column). `set_repeat` gives the tiled ground and cliff textures Repeat
  wrapping; the gate atlases stay clamped.
- Bug: the ground PNGs carry the BC3 alpha block (a mask, mean ~50%), so
  the ground was drawn half transparent and the sky colour showed through
  as blue streaks. `load_ground_texture` forces alpha to 255 at load
  (the PNGs on disk are unchanged).
- Bug: the 21 per-world ground textures in `ground_lib` never got a mip
  chain (only the old fixed textures went through
  `set_trilinear_mipmaps`), so every world's ground aliased into streaks
  and blue/grey moire at range. They now get trilinear mips.
- Trilinear alone smears a finely tiled ground to its average colour a
  few metres ahead of a low FPV camera, so `set_anisotropy(t, 8)` adds 8x
  anisotropic filtering (GL_EXT_texture_filter_anisotropic, raw GL from
  main.rs; vendor-mq untouched; the previous texture binding is restored
  so miniquad's binding cache stays valid; no-op if the driver lacks it).
- `ground_tile_m(world)` replaces the flat `x / 65` UV with a per-world
  repeat size in metres. No original-game captures are in the repo, so
  the table is set from the physical size of what each texture shows
  (512 px per repeat, texels/m = 512 / tile):

  | world | tile (m) | texels/m | texture shows |
  |---|---|---|---|
  | ChinaRace | 4 | 128 | fine gravel / terrazzo |
  | Forges, IronMine | 5 | 102 | cobbles, river stones, rubble |
  | MegaBando | 6 | 85 | grass / dirt fields |
  | CementFactory | 8 | 64 | asphalt, concrete slabs |
  | DesertLostTemple, WinterMood | 8 | 64 | sand ripples, snow road tracks |
  | SpecialBeef | 24 | 21 | grass-card gradient (bands if tiled small) |
  | Alizol | 65 | 8 | foliage atlas, wrong texture (unchanged) |
  | fallback grass/snow | 8 | 32 (256 px) | |

- Before/after sheet (Alpine, Paris, Forges, on the pad and in flight):
  grass, asphalt and cobbles now read at their real scale instead of
  streaks.
- Open: a screenshot-measured calibration needs original-game captures
  (3 distances per world). Drop them in the repo and the table can be
  refined. Texture problems seen while checking: `ground_alizol.png` is a
  foliage card atlas, and forges / cement show
  smeared mirrored bands (2:1 sources squeezed to 512x512), which read as
  streaks at grazing angles.

## Round 25 - sun shading, shadow, sky, haze (issues #13, #15)

- `Palette` gained `sun` (unit vector to the sun), `sun_col`, `haze` and
  `fog` (start, full). One field set per world, used by both the shading
  and the sky. Sun elevation by biome (desert 62 deg, WinterMood 22 deg,
  alpine 40, city 46, stadium 52, industrial 36, rural 38); azimuth from
  the world seed, so each world is lit from its own side.
- Terrain: per-vertex normals from central differences of the height
  grid; Lambert + 0.42 ambient baked into the ground and cliff vertex
  colours, normalised so flat ground keeps its old (hand-tuned) brightness.
  Slopes facing away from the sun are darker and the basin reads with form.
  Gate planks (`bar3d`) get two-sided Lambert against the world sun.
- Blob shadow: a 14-segment soft disc under the drone, each vertex on the
  terrain it covers, radius 0.22 m + 3% of height, alpha 0.5 fading to 0
  at 25 m above ground.
- Sky: a gradient dome (radius 4.5 km, inside the 10 km far plane) around
  the camera: haze at the horizon to the palette sky at 30 deg to a deeper
  zenith, haze below the horizon. Sun disc + wide soft glow billboard at
  `pal.sun`. `TRYP_LOOKSUN=1` aims the camera at the sun for checks.
- Distance fog: a world material (default 3D shader + per-fragment fog
  toward `pal.haze` by distance from the camera, smoothstep between the
  fog range, max 92%). All world geometry draws with it; the HUD goes
  back to the default material. Fog lives in the shader because vertex
  colours clamp at 1.0; the haze colour is <= 1.0 so nothing clips.

## Round 26 - quad airframe with spinning props (issue #17)

- `build_quad_mesh()`: one body-space mesh built at boot (bottom + top
  carbon plates, stack, orange battery, camera pod at the nose, four X
  arms, four motor cans with orange bells), fixed per-face shading.
  QUAD_ARM 0.11 m (220 mm motor-to-motor), PROP_R 0.0635 m (5").
- `build_props(spin, rpm/RPM_FULL)`: two crossed blades per motor,
  alternating spin direction; from 20% to 40% rpm the blades fade and a
  translucent disc fades in (motion blur). Rebuilt per frame (~200 verts).
- Both draw under `push_model_matrix(rot, pos)`: one instance, model
  matrix only. Chase cam shows it; FPV hides it as before.

## Round 27 - gate and terrain collisions, crash + respawn (issue #14)

(The respawn below is AFTER A CRASH: QUICK today, see [After a crash](#after-a-crash).)

- `Gate::bars()` gives the solid frame as segments, matching what is
  drawn: two posts + top bar (or the triangle's three sides) plus the
  support legs. The drone (radius 0.17 m, prop tips) collides with them
  as capsules (bar radius 0.1 m): pushed out along the contact normal,
  velocity into the bar removed with a 0.3 bounce, the gate flashes, and a
  synthesized thud plays.
- Hits faster than 7 m/s into a bar, or 5 m/s into the terrain (along
  `Terrain::normal`), crash: motors cut, the airframe tumbles about the
  impact axis, a synthesized crunch plays, and after 1.5 s the drone
  respawns 2.5 m past the last passed gate (or on the pad), level and
  facing down the course, with +2 s on the race clock. No gate scores
  while crashed or on the respawn frame. Softer ground contact still lands.
- Collision only runs inside `Drone::update`, so it is paused with the sim.
- Tests: `collision_tests` (3 m/s bump bounces without passing through;
  15 m/s hit crashes and respawns at the last gate with the penalty; a
  12 m/s nose dive crashes, a 2 m/s touchdown lands). The ghost test now
  flies a scripted altitude hold in angle mode with no gates, so it stays
  airborne for the whole minute instead of sliding on the ground.
- The demo autopilot still flies all 26 QuarryMaster gates with no crash
  (86.8 s).

## Round 28 - course minimap (issue #16)

- `draw_minimap`: 180 px panel, bottom-right. North-up (screen up = -z).
  Polyline from the start pad through every gate of the live gate list,
  flown legs green and the rest grey; passed gates as solid dots, the next
  gate a yellow dot, the finish a small checker, the start a green square.
  The drone is an orange heading arrow (nose direction projected on the
  ground). The fit (uniform scale, 12 px margin) is recomputed from the
  gates every frame, so a course change rescales it.
- Hidden while a menu or calibration screen is up.
- OPTIONS row 10 MINIMAP ON/OFF (RECALIBRATE moves to row 11), persisted in
  options.json; files written before this load with the minimap on
  (`#[serde(default)]`, covered by a test).

## Round 29 - wind layer (issue #5, item 3 only)

- `make_wind()`: a 6 s seamless loop of low gusty air noise (two
  lowpasses band it to ~60-700 Hz; 0.5/1.5 Hz gust swell in whole cycles;
  filters run twice over the periodic noise, so the seam does not click).
  Fully synthesized.
- Started with the prop loop on arming, looped at volume 0. Volume is
  `0.5 * wind_gain(airspeed)`, where airspeed = drone velocity minus the
  wind preset's air movement and `wind_gain` is a smoothstep from 2 to
  32 m/s. Smoothed at ~6 Hz, ducked by the ESC pause, scaled by AUDIO
  VOLUME. The prop loop and its arm/spool behaviour are unchanged.
- Not done: items 1, 2 and 4 of issue #5 (loading decoded loops from the
  original game's sound files). Those files are another studio's
  copyrighted assets and this repo is public, so the replica keeps
  synthesizing its motor sound.
- Test: the WAV header byte-rate = sample_rate * block_align, the loop is
  >= 4 s, the seam step is no bigger than a normal sample step, and the
  gain curve endpoints hold.

## Round 30 - crash feedback (issues #27, #28)

- Builds on the round 27 collisions (#14). `Drone` records `crash_v`
  (impact speed) and `crashes` (per run; R or a new race resets it).
- On a crash: the motors cut to 0 rpm, so the props visibly spin down and
  the motor sound follows them down; after the respawn they spool up from
  zero. Camera shake (three incommensurate sines on position and target,
  amplitude from the impact, decaying ~5/s) in both cameras. Red screen-
  edge vignette fading over ~1 s, plus a brief full-frame tint on hard
  hits. "CRASHED  NN km/h" in red while down, and "CRASHES n" under the
  HUD's GATES/TIME block. Gate bumps give a small shake and flash.
- `TRYP_CRASH_AT=<tick>` slams the drone into the ground for headless
  checks: the shot shows the red vignette, CRASHED 49 km/h, CRASHES 1 and
  the tumbling quad.
- Not done: controller rumble (Linux joydev has no force feedback; that
  needs evdev FF and is issue #43).

## Round 31 - wind gusts (issue #36) and a real battery (issue #39)

- Gusts: `gust_accel(t, wind_preset_mult, exposure, agl)` is slow noise from
  incommensurate sines: bursts along the wind direction (up to ~2.2 m/s^2
  at full exposure) plus a smaller lateral sway, scaled by the WIND preset
  (OFF = none), the world's `gust_exposure` (alpine 1.3, desert 1.15,
  industrial/rural 1.0, stadium 0.6, city 0.45) and height above ground
  (sheltered near the floor, full by ~25 m). The main loop sets
  `drone.gust` each frame and `Drone::update` integrates it; tests leave it
  at zero. Gusts also feed the wind audio layer (round 29). No foliage
  sway yet: there is no foliage to sway (#31).
- Battery: pack current is now 45 A x (rpm fraction)^1.5 + 0.25 A per m/s
  of airspeed (was rpm^2 only). The OSD BAT line shows percent plus
  minutes left at the smoothed current draw ("BAT 90%  3:26"). Under 10%
  it blinks red with a LOW BATTERY banner; at 0% the motors cut (target
  rpm 0), the quad drops and lands or crashes (the round 27 ground rule),
  and the banner reads BATTERY EMPTY.
- Demo: still finishes all 26 QuarryMaster gates, but in 117.8 s instead
  of 86.8 s. The autopilot does not correct for gusts and sometimes
  grinds along a post before it gets through.
- Tests: gusts are zero with WIND off, a ridge gusts >2x a street, gusts
  are weaker near the ground and stay under 6 m/s^2; an empty pack cuts
  the motors at full stick and the quad comes down; draw grows with
  throttle.
- Music: the game's own menu track (Chill/valley_by_lolek from
  TrypFPV/Content/Audio/Music/playlist) decoded from its SEEK/IMA-ADPCM
  container and played as the menu music; the synth pad stays as fallback
  when assets/orig/music_menu.wav is absent (tools/rar-extract/musdec.mjs
  is the decoder, windtrim.mjs resamples/trims).
- Wind: the original's five speed-band wind loops (wind_5to30 ... wind_
  110toEnd) decoded the same way and crossfaded linearly between band
  centres by airspeed; the synth wind layer remains the fallback.
- Impacts: Impact_Dirt_F1_1 (thud), Impact_Metal_F3_1 + CameraBreaking_
  Transient_01 + props_stopNgo layered on a crash, all from the game's
  SoundWaves/SFX/Surfaces/Impacts paks; the synth hit stays as fallback.
- UI: TrypFPV_SFX_UI_RatchetClicking_01 is the menu hover/confirm click;
  the synth blip stays as fallback.
- Levels: the ported originals are much hotter than the synths, so
  AUDIO_LEVELS gained six steps down to 10% (default 80%) and the music
  bed drops 0.22 -> 0.16. Every decoded file is normalized by RMS
  target (music 0.28, wind 0.35, impacts 0.5, camera/UI 0.4-0.45):
  peak-normalizing crushed source material left RMS ~0.7, a wall of
  sound ~5x the synth bed, which is what made the menu music loud.

## Round 32 - finish sequence (issue #37) and ghost duel splits (issue #42)

- Finish: for the first 3 s the camera breaks to a slow orbit around the
  drone (4 m out, rising), then the race view returns behind the card.
  The old scattered FINISH / MEDAL / NEW RECORD texts are one centred
  results card: TIME, GATES n/N, BEST (the best before this run, or
  "first run"), DELTA vs that best (green ahead, red behind), MEDAL, NEW
  RECORD, and "R retry · Q menu". Q on the card opens the menu. The medal
  ladder on the right stays. The auto-restart waits 6 s instead of 4 s,
  so the card can be read. The gate popup is hidden once the card is up.
- Ghost duel: `Ghost.splits` holds the race time at every gate pass
  (`#[serde(default)]`, so older ghost files load with none). During a
  run, each gate pass compares with the best run's split at that gate:
  "DELTA +0.42" plus a small +-2 s bar under the HUD time block, and the
  gate popup gets the delta too. After the finish, a SPLITS VS BEST panel
  lists every gate's delta (13 per column) when a best existed.
- Test: an old ghost JSON without splits loads, and splits round-trip.

## Round 33: per-world obstacles (#29, #31, #32)

- Extends Timothy's `build_obstacles` layer instead of rewriting it. `Obstacle` keeps `{p, r, tree, flash}` and gains `sp: Species` (Broadleaf, Pine, Palm, DeadTree, Boulder, Barrier, Crate). Destructibles (#30, #41) can add `hp` on top.
- `obstacle_profile(world, kind)` sets density, tree share, species lists and the race-line clearance per world family: Alpine/WinterMood dense pines (620 tries, 70 % trees), Rural mixed broadleaf/pine, Desert sparse palms, dead trees and sandstone boulders, City and Stadium concrete jersey barriers and crates with the odd park tree, Industrial dead trees, crates, barriers and boulders, QuarryValley mostly boulders.
- Collision height comes from `Species::height_k` via `Obstacle::top()`; the push-out + velocity kill + flash contract is unchanged.
- `draw_obstacle` draws each species as a draw_cube stack. Boulders take the world cliff colour, snow worlds get frosted canopies and snow-tipped pines.
- Test `every_world_scatters_its_own_species_off_the_race_line` checks species per world, the clear corridor, collision tops and a stable layout across rebuilds.

## Round 34: destructible obstacles (#30)

- `Obstacle` gains `hp`, `fall` and `fall_dir` on top of `{p, r, tree, flash, sp}`. `Species::hp(r)`: crates 6, dead trees 8, palms 14, pines and broadleaf trees under r 2.4 take 18 (m/s of impact speed). Boulders, jersey barriers and big trees never break.
- Collision moved into `Obstacle::collide`. Below 3 m/s nothing takes damage. A hit that uses up the hp breaks the obstacle: the drone smashes through keeping 70 % of its speed instead of bouncing, and the obstacle stops colliding. Otherwise the #29 push-out + velocity kill + flash is unchanged.
- Broken trees topple about their base away from the drone over 0.7 s (ease-out to ~83 degrees). Crates are crushed flat. Drawn by pushing `Obstacle::fallen_model()` around `draw_obstacle`.
- Everything stands back up on every restart path (R, auto-restart after the results card, disqualification, race start).
- Test `breakables_snap_on_hard_hits_and_rock_never_does`.

## Round 36: frustum culling (#120)

- `Frustum::from_matrix(cam.matrix())` pulls the six clip planes out of the camera matrix every frame (Gribb/Hartmann, GL clip space). `sees(c, r)` rejects a bounding sphere only when it lies fully outside one plane.
- Landmarks are culled with their box half-diagonal. Obstacles are culled with a sphere around the whole stack (centre at half height, radius max(height, 3r)), so a toppled tree still fits. Collision is untouched because only drawing is skipped.
- Test `frustum_culls_only_what_is_fully_off_screen` (ahead, behind, far right, above, and a sphere straddling the edge).
## Round 35: OSD instruments (#100, #101, #103)

- Compass tape (#100): an amber caret marks the next gate's bearing. When the gate is outside the tape's +-62 degree window, an arrow pinned to that edge points toward it. `compass_deg(v)` uses the tape's convention (heading = -yaw, 0 = N).
- G meter (#101): `GMeter` takes proper acceleration (gravity included, so 1.0 when hovering and 0 in free fall) from the velocity history, smoothed over ~0.12 s. The peak holds for 2 s and then decays. Steps above 30 G are respawn teleports and are ignored. Shown as "G x.x  PK y.y" with a 0–6 G bar in the right column. Display only, with no gameplay effect.
- Pitch ladder (#103): the old +-30 degree ticks become a full +-90 range with bars every 10 degrees. Bars are numbered at both ends, solid above the horizon, dashed below, with end ticks pointing toward the horizon. Only bars within +-130 px of the centre are drawn. The ladder rolls with the horizon line.
- Tests `g_meter_reads_hover_freefall_and_turns` and `compass_bearing_matches_the_heading_tape`.
## Round 37: colour-blind safe gates (#125)

- OPTIONS row 13 COLOURBLIND (RECALIBRATE moves to row 14). Saved as `Opts.cb_gates` with `#[serde(default)]`, so old options.json files load with it off. TRYP_CB=1 forces it on for headless shots.
- `gate_colors(i, next, n, cb)` returns (frame, corners). The default palette is unchanged: rainbow frames, a green next gate and yellow next corners. Colour-blind mode codes by brightness instead of hue: the next gate is orange with black corners, upcoming gates are white and gates already flown are dim grey. `next_marker_color` turns the next-gate diamond and edge arrow orange to match.
- Test `colourblind_gates_are_luminance_coded_and_old_options_load` checks the luminance steps, corner contrast, the unchanged default and an old options file.
## Round 38: ground-effect cushion (#88)

- `ground_effect(agl)`: below 2 m above the drawn terrain, thrust gets up to +12 % and a descent is damped by up to 2.5 /s. Both scale with (1 - h/2)^2 and are exactly zero from 2 m up, so cruising flight is unchanged. Climbing is never damped, only sinking.
- Applied inside `Drone::update` before integration, from the same terrain height the ground contact uses.
- A hard nose-in still crashes: a 12 m/s dive at 0.1 m loses about 4 % in the last frame. The existing crash test passes unchanged.
- Test `ground_effect_cushions_low_and_vanishes_high`: the curve values, plus an unpowered 2 m drop at 6 m/s that touches down slower than gravity alone would give (5–8 m/s).
- Demo autopilot run: gates in order with no crash.
## Round 39: motor-torque roll coupling (#87)

- `torque_kick`: every change of commanded yaw rate adds `TORQUE_K` = 0.18 rad/s of roll per rad/s of change, in the opposite direction (left yaw rolls right), and the kick decays at 5 /s (~0.2 s). It is driven by the commanded yaw rate (`yaw * RATE_YAW * rate[2]` in acro, the 220 deg/s angle-mode rate otherwise), so it follows the RATE profile.
- Acro adds it to the body roll rate. Angle mode adds it to the roll target step, and self-levelling then takes it back out.
- It follows the change in yaw, not the yaw rate itself, so a held yaw doesn't slowly drift the quad over. A real flight controller cancels the steady torque, and only the spin-up transient shows through.
- Test `yaw_input_kicks_a_small_opposite_roll_that_fades`: the peak is between 0.5 and 12 degrees in both modes, it fades under steady yaw, angle mode levels out, left yaw rolls the same way as a right-roll input, and it scales with the rate.
- Demo autopilot: gates in order with no crash.

## Round 40: tired pack + battery OSD (#89, #102)

- The pack voltage follows the load with a 0.35 s lag (`PACK_V_TAU`), so it dips on a punch and visibly recovers at idle. Thrust already scales with volts², so the sag is felt as well as shown.
- `low_battery_limits(soc)`: below 20 % charge, the rpm ceiling falls linearly to 55 % of the throttle range and spool-up gets up to 1.8x slower, so full throttle goes soft before the pack dies. An empty pack still cuts the motors (#39).
- OSD battery line: `BAT 23.1V 94%  3:25`, with pack volts from the sag model and time left at the 4 s averaged draw.
- Test `tired_pack_sags_recovers_and_softens_full_throttle`.

## Round 41: next-gate ground chevrons (#78)

- `gate_chevrons(gate, terrain, from)`: three V marks on the ground 4, 7 and 10 m before a gate, pointing through it along the direction of travel (+normal, the same side as the crossing test). They fade in from 150 m to 110 m.
- Drawn for the next three gates while racing. Each mark is two flat arms under a model matrix (gate heading, then ±0.65 rad per arm), in the next-gate marker colour, so colour-blind mode turns them orange too. Frustum-culled.
- Original geometry, no texture from the original game.
- Test `ground_chevrons_point_through_the_gate_and_fade_in`. Headless FPV shot confirms the marks point at the gate ahead.

## Round 42: windsocks and flags (#106)

- `windsock_spots`: a windsock 10 m beside every sixth gate (2, 8, 14, 20, ...). Flags go on top of the four tallest landmarks (over 8 m).
- `windsock_pose(wind_ms, t, phase)`: droop is 1.35 rad × (1 − ws/8), so a calm sock hangs and one from ~8 m/s stands level. Flutter amplitude (0.04 + 0.035·ws, capped at 0.4 rad) and frequency (1.5 + 0.6·ws Hz) both grow with the WIND preset (0.2 / 1 / 2 / 10 m/s).
- `draw_wind_marker` chains a model matrix down the segments: the downwind heading matches the sim's wind push, each segment adds its own flutter and a little extra droop. Socks are orange and white, flags red and white. Frustum-culled.
- Test `windsocks_read_the_wind_preset` checks droop and flutter ordering across presets, that the heading matches the sim's wind vector, and that socks are clear of the gate openings.

## Round 43: local top-5 leaderboard (#96)

- `Leaderboard { courses: BTreeMap<"World/Course", Vec<LbEntry { time, ctrl, date }>> }` keeps the best five per course. `insert` returns the new run's rank when it makes the board.
- Saved as leaderboard.json through `data_paths`, next to options.json and the ghost files, and gitignored like them. The issue asked for data/leaderboard.json, but data/ holds compiled-in game data, so runtime saves stay out of it.
- `ctrl` is PAD when a joystick is live, otherwise KBD. `date` is the UTC date from `ymd_from_days` (civil-from-days), so no date crate is needed. Warped test runs don't count.
- `draw_top5`: on the finish screen under the medal ladder (the new entry in green, "YOU MADE IT"), and in the menu's course list for the highlighted course.
- Test `leaderboard_keeps_the_best_five_in_order` covers ordering, the cap, ranks, a JSON round trip and dates. A headless full lap shows the run inserted at #3 on a seeded board.

## Round 44: far horizon silhouettes (#79)

- `build_horizon(pal)`: two closed ridge rings around the basin centre, at 1500 m (1.5x the 1 km world radius) and 2200 m. Each has 180 segments, both windings and 724 vertices, so it fits u16 indices. Ridge height (`horizon_ridge_h`) is a seeded sum of four sines, so each world has a stable skyline.
- Colours are the haze pulled toward the cliff tone, with the far ring paler. Rings are drawn right after the sky and sun and before the fog material, so fog doesn't wash them into the sky. Rebuilt only when the world or seed changes.
- Dead end: the first heights (90–250 m) sat entirely behind the basin's own cliff rim, about 6° from the centre, and never showed. A red-tinted debug pass confirmed it. The near ring now peaks at 260 ± 140 m and the far ring at 420 ± 200 m.
- Test `horizon_rings_are_closed_seeded_and_u16_safe`.

## Round 45: gate combo multiplier (#94)

- `Combo`: gates passed within `COMBO_WINDOW` (5 s) of each other chain. The multiplier is x1 for the first gate plus 0.25 per chained gate, up to x4, and each gate scores 100 × multiplier. A gap past the window, a crash or a restart breaks the chain. The score is kept for the run, a restart resets it, and the start trigger (gate 0) doesn't count.
- HUD (right column): `COMBO x1.75` with a draining window bar while a chain is live (2+ gates), then `SCORE n`. The finish screen adds `SCORE n  best x…` under the card.
- Uses the same gate-progress hook as the #118 streak chime, so it works wherever gates are scored (races and challenges).
- Test `combo_chains_inside_the_window_and_breaks_outside`.

## Round 46: crash marks (#45)

- `Decal { p, n, size, born, snow }` is placed on the ground under each crash: terrain height + 4 cm, tilted to the terrain normal, 1.2 m + 0.08 × impact speed (max 4 m).
- Scorch (dark rim + darker core) normally, or a disturbed-snow patch (pale blue-grey) in snow worlds. Each mark gets a per-spot twist and an offset second rim so they don't read as identical squares.
- Full opacity for 20 s, then a linear fade to nothing at 30 s. Session only: the newest 24 are kept and faded ones are dropped. Frustum-culled.
- Checked with a red/blue debug tint that the mark lands where the drone hit (TRYP_CRASH_AT=150, shot at 162).
- Test `crash_marks_sit_on_the_ground_fade_and_cap`.

## Round 47: return-to-home (#92)

- Press H to start RTH, and press H again or move any stick past 0.25 to cancel. It won't start on the pad or while crashed, and a crash or the menu cancels it.
- `rth_step(phase, drone, home, ground_y, dt)` is a state machine: Climb to 25 m above the pad (or stay higher if already above), Cruise straight back at up to 14 m/s while yawing toward home, Hold for 1.5 s once within 3 m and below 2 m/s, then Descend at 2 m/s, easing to 0.6 m/s for the last 4 m. Off at touchdown: control goes back to the pilot, keyboard throttle is zeroed and the pilot's acro/angle mode is restored. RTH flies in angle mode and reuses the demo autopilot's body-frame velocity controller.
- HUD: blinking amber `RTH  CLIMB / HOME n m / HOLD / LANDING` under the compass. The key help line gains "H home".
- Test `rth_climbs_flies_home_holds_and_lands`: a real `Drone::update` sim from 190 m out, moving away, goes through every phase and lands within 4 m of the pad with no crash.

## Round 48: cracked props + repair (#90)

- A crash at 10 m/s or more (`HARD_CRASH_V`) sets `Drone.damaged`. It survives the respawn, and only a restart (R, a new race) or the repair clears it.
- While damaged, thrust is at 90 % and `prop_wobble` adds a small deterministic pitch/roll body-rate shake from incommensurate sines (no RNG), scaled by rpm. The hiss layer of the prop sound comes up about 1.8x with a 23 Hz flutter as an off-balance buzz.
- Repair: `repair_step` needs the quad landed (under 0.4 m AGL and 1 m/s) with throttle above 0.8 and full yaw for 2 s. Letting go resets the hold, and the motors are held off while the gesture runs so it doesn't take off.
- HUD: red `PROPS DAMAGED - LAND, HOLD THR + YAW TO REPAIR` with a green progress bar while holding.
- Test `hard_crash_cracks_props_until_the_repair_gesture`.

## Round 49: controller hotplug (#122)

- Bug fixed: unplugging the pad mid-flight left its last stick positions in `PAD_RAW`, so the quad kept flying the frozen sticks (often full throttle). The poll thread now publishes its open-node count (`PAD_OPEN`). `publish_pad_count` clears `PAD_RAW` when the last node goes, and the input falls back to the keyboard.
- Smooth handover: on a disconnect, the keyboard throttle is seeded with the last throttle flown, so the quad keeps roughly hovering instead of dropping.
- CAL is never touched by the poll thread, so the calibration survives an unplug/replug. The poll thread already rescanned js0–js3 every 500 ms.
- HUD: a 3 s fading notice, either `CONTROLLER CONNECTED - CALIBRATION KEPT / NOT CALIBRATED` or `CONTROLLER DISCONNECTED - KEYBOARD`. Edges come from `pad_edge(prev, now)`, so a second pad isn't a new connect.
- Tests `pad_hotplug_edges` and `unplugging_the_last_pad_drops_its_latched_sticks`. The container has no js device, so the HUD notice itself was not screenshot.

## Round 50: bird flocks (#110)

- Rural and alpine worlds get small V-form flocks of seven birds, one beside every fifth gate (35 m off the line), alternating between circling 25 m up and perched on the ground. Open freestyle sessions get four flocks on a 120 m ring.
- When the drone comes within 30 m of any bird, the whole flock bursts away from it and climbs, each bird peeling off at its own angle. After 7 s they fly back and settle into their V (boid-lite: seek the formation seat, plus a short-range separation push and a ground clamp).
- Birds are crow-sized silhouettes with flapping wings (folded when perched), frustum-culled and drawn within 300 m. They freeze while paused.
- Fixed a doubled `#[test]` from the terrain-realism commit that left the wind-loop WAV test unregistered and the test build with two warnings.
- Tests: `flock_scatters_near_the_drone_and_regroups`, `flocks_only_in_rural_and_alpine_worlds` (72/72 pass).

## Round 51: render scale (#121)

- New OPTIONS row RENDER SCALE (0.75x / 1.00x / 1.25x), saved in options.json as `rscale`. Older files load at 1.00x. KEY BINDINGS moved to row 15 and RECALIBRATE to row 16.
- At 0.75x or 1.25x the 3D scene renders into an offscreen target (with depth) at that multiple of the window size, then is stretched over the window with linear filtering. The HUD, menus and glare still draw at native resolution, so the text stays sharp. At 1.00x nothing changes: the scene draws straight to the window.
- The target is rebuilt when the window size or the scale changes. Headless hook: `TRYP_RSCALE=<0|1|2>`.
- Test: `render_scale_sizes_and_old_options_default_to_native` (76/76 pass).

## Round 52: challenge medals (#99)

- Every challenge in `data/worlds.json` now carries a `challenge_targets` entry (name -> gold-tier seconds, generated per challenge: per-world base plus a name-hash jitter, 35-90 s). Older worlds without the key load an empty map and medall on the global ladder as before.
- `chal_medal()` awards bronze at the target, silver at 90 %, gold at 80 %; a run slower than the target medalls "NO MEDAL" on the finish card. Challenge courses medall on their target; races keep the DA_QuarryValley_SimpleLine ladder.
- The menu tags challenge rows with the medal the best ghost time earned against the target (gold/silver/bronze coloured), so a set ghost shows as [GOLD]/[SILVER]/[BRONZE] beside the name.
- Tests: `chal_medal_tiers_are_bronze_silver_gold`, `target_for_resolves_challenge_keys_only`, `every_challenge_carries_a_plausible_target` (80/80 pass).

## Round 53: photo mode (#97)

- F2 in flight toggles photo mode. The sim freezes (no race clock, no gates, no scoring, motor and wind sound muted), the HUD disappears, and a free camera starts where the view was.
- Controls: WASD move level, Q/E sink/rise, Shift moves fast, arrows or right-mouse drag look. The camera stays above the ground. ESC or F2 leaves, and the throttle is restored to what it was.
- Enter or F12 saves the clean frame (no HUD, no hint) to `data/photos/YYYY-MM-DD_HHMMSS.png` (UTC), followed by a white shutter flash. data/photos/ is gitignored.
- Headless hooks: `TRYP_PHOTO=1` starts in photo mode, `TRYP_PHOTO_SNAP=<frame>` takes a photo on that frame.
- Test: `photo_camera_moves_level_and_names_files_by_time` (81/81 pass).

## Round 54: photo ceiling clamp (#97)

- Photo-mode free cameras are clamped by `photo_ceil()`: a hand's width above the ground (the floor margin round 53 already had) up to `PHOTO_CEIL_M = 600.0`, above the cloud layer where there is nothing to photograph.
- Tests: `photo97_ceiling_tests` covers the `photo_dir` attitude signs, the entry yaw/pitch roundtrip, level-heading flight, and the two-way clamp (85/85 pass).

## Round 55: screen readback without get_screen_data (#177)

- The photo snap and the TRYP_SHOT / TRYP_SHOT_ON_FINISH hooks now read the window with `read_screen()`, a plain `glReadPixels` call. They no longer use macroquad's `get_screen_data()`.
- `get_screen_data()` creates a new render texture on every call and never frees it. It also binds that texture with a raw `glBindTexture` that miniquad's texture cache doesn't see, so the next frame can draw with the wrong texture bound. That fits the three-band frame that #177 reports right after a snap.
- vendor-mq is untouched.
- The #177 artifact doesn't reproduce on this machine's Xvfb/Mesa, before or after the change, at render scales 0.75x, 1x and 1.25x. The saved photo and the following frame's shot are both clean here. Please confirm on the setup that showed it.
- cargo test 85/85.

## Round 56: grab_screen binding restore (#177)

- Vendored macroquad's `grab_screen()` bound its scratch texture with raw `glBindTexture` behind miniquad's texture-cache back and never restored it, so the frame after any `get_screen_data()` call could draw with the wrong texture bound (the three-band frame #177 reported). It now saves `GL_TEXTURE_BINDING_2D` and restores it after the copy.
- Complements round 55: the game itself no longer uses `get_screen_data()`; this makes the API correct for every caller.
- Verified on the setup that reproduces the artifact: the frame after a snap is clean with the fix, banded without it.

## Round 57: scatter stays out of water and structures (#182)

- New `scatter_blocked(p, r, landmarks, structs)`. A ground item is rejected when its footprint (with its radius as margin) overlaps a landmark box or a freestyle structure and the ground there is below that box's top. One rule covers the water slabs (harbour, inlet, lake, oasis, river, pond, pool), buildings and freestyle walls/tunnels/crates. The Fjordland sea slab, which lies under the island, still lets trees grow on the island.
- Trees, boulders, barriers and crates (`build_obstacles`) and the faceted valley rocks (`build_rocks`) both use it, in all worlds. Freestyle now builds its structures first and the scatter second, so it can avoid them. Rejected rocks still consume their random draws, so the other rocks keep their old spots.
- Test: `scatter_stays_out_of_water_buildings_and_structures` (synthetic pond/hall/crate/sea cases plus six real worlds with their landmarks and freestyle structures). cargo test 86/86. A top-down AlpineRide shot shows the lake clear of pines.

## Round 57: start gate frame + freestyle separation (#181)

- The start arch's top bar used to stop 1.6 m short of each post (and float 2.5 cm above them), so the frame read as three pieces. `start_arch_frame()` now overlaps bar and posts in both axes; two unit tests pin the overlaps and the beacon seating.
- The runway, arch and beacon draw only on race courses: freestyle (an open playground) keeps no start gate or pad.
- `TRYP_CAMPOS`/`TRYP_CAMTGT` park the camera for close-up geometry checks; the verification shots are `out/gate181{a,b,c,f}.png`.
## Round 58: water you can splash through (#183)

- A landmark counts as water when it's a flat slab (at most 2 m tall, at least 10 m wide) and clearly blue. That covers the harbour, inlet, lake, oasis, Seine, river and pool. The frozen pond is pale, so it stays ice. The surface height is the slab's exact top.
- Crossing the surface in either direction throws a crown of droplets (more and faster for a faster crossing; they fall under gravity and fade) and plays a synthesised splash: a hiss, a falling plunk and a short bubbly tail, since the original game ships no water sound. The splash is louder at speed.
- While under the surface the quad gets exponential drag, 1.6/s horizontal and 2.4/s vertical, so it slows visibly on the HUD speed. Water is never solid. A restart teleport out of the water doesn't count as a crossing.
- Headless hook: `TRYP_WATER_DROP=<tick>` drops the quad into the deepest visible water. In the AlpineRide lake the log shows entry at 14 m/s and exit at 11 m/s.
- Test: `water_slabs_splash_and_drag_but_are_not_solid`. cargo test 92/92.

## Round 59: ground stops reading as one repeating pattern (#180)

- New `ground_uv`: the ground texture is turned off the grid axes (17 deg, or 35 deg in snow worlds), then bent by two octaves of value-noise domain warp (~70 m and ~28 m). Rows of repeats curve and change direction instead of running in straight lines across the basin. Neighbouring vertices stay close in UV, so there's no tearing between cells.
- Snow worlds: the snow texture was decoded from a road and carries tyre strips at u 0.19–0.34 and 0.69–0.84. Its u is now folded with a continuous triangle wave into the clean band 0.37–0.63, so only plain snow grain is ever sampled. The strips are gone from the snowfield, and the worn course ribbon keeps its tracks.
- New `ground_shade`: broad ~80 m light/dark patches in every world, plus long wind-drift bands in snow, stretched along the wind direction. Shade only darkens (0.82–1.0), because vertex colours clamp.
- Per-world textures, tile sizes and the course ribbon are unchanged. Checked with a WinterMood FPV shot (no strips), a WinterMood top-down before/after and a QuarryValley top-down.
- Test: `ground_uv_breaks_the_grid_and_snow_avoids_the_strips`. cargo test 93/93.

## Round 60: gates wear the original's palette (#77)

- The replica's start/race gates were flat-colour bars; the original's look is proven from its material graph (`MI_Shapes_Gates_V1` -> `M_Master_FPV_Gate` -> `T_Forme_Gates_V1_BC`): teal+white ring bands on a mustard ground, with teardrop flags on the posts.
- New procedural textures bake that in: a 128x16 gate-ring strip (teal 14 px / white 14 px / mustard 4 px, four periods per bar) painted onto the frame bars through `bar3d`'s texture slot, and a mustard teardrop with a white rim on the post tops, facing the direction of travel.
- The fog shader multiplies vertex colour x texture, so the colour-blind flown/next feedback survives as a tint on top of the palette (`frame_tint`).
- `TRYP_GATECAM=n[,dist]` parks the camera in front of gate n (default 14 m) so the palette can be checked at distance and up close.
- Tests: band period law, teardrop mask law, ring strip opacity, frame_tint feedback law. cargo test 96/96.

## Round 61: scatter lands on the map (follow-up to #184)

- **Bug fix, big visible change.** `build_obstacles`, `build_freestyle` (scattered clusters) and `ground_foliage` scaled a 24-bit xorshift value by `3.0518e-5`, which is a 15-bit scale. Their "0..1" was really 0..512, so almost every tree, boulder, barrier and crate, the scattered freestyle clusters and most ground foliage landed hundreds of km off the map. AlpineRide had 1 pine in reach. Now it's 0..1, and the worlds get the forests, rock fields and clusters their profiles asked for (AlpineRide: ~410 pines carrying the #194 leaf cards). The race-line keep-out and the #182 water/structure keep-outs still apply. The demo lap through AlpineRide hits no obstacles.
- main had 2 failing tests from #194. `ground_foliage_stays_off_the_race_line_and_in_the_keep_outs` passes now that the foliage lands where the keep-outs are. `foliage_mesh_is_two_sided_and_deterministic` expected 6 indices per card, but `add_card` indexes each quad in both windings (12). The assertion is corrected.
- New test `foliage_fits_u16_indices_in_every_world`: with the denser worlds, the single foliage mesh still fits in u16 indices in six worlds. cargo test 101/101.

## Round 62: prop wash on the ground (#34, #86)

(Replaced by `src/downwash.rs`, see "Rotor wash" at the end.)

- Below 3 m above the ground (or above the water surface) the downwash throws a ring of small grains out from under the quad. They spread along the ground, slow down, settle and fade in under a second. The rate goes up toward the ground and with throttle (`wash_rate`), and it's capped at 360 live grains. Nothing comes off while the quad sits on the pad.
- The tint comes from the world (`wash_color`): its ground colour for dust, sand and gravel, white in snow worlds, and white-blue spray over water.
- Snow worlds (#86): while the wash is strong, a pale scoured disc with a brighter swept arm is left on the snow every 0.25 s. Each mark fades over 2.5 s, and at most 16 are kept.
- Headless hook: `TRYP_WASH_LOW=1` pins the quad 1.2 m above the ground once the race is live. Checked in WinterMood and DesertLostTemple.
- Test: `prop_wash_kicks_up_near_the_ground_only`. cargo test 102/102.

## Round 63: city windows light up at night (#107)

- In City-kind worlds with NIGHT MODE on, every building-sized landmark box (at least 6 m tall and 4 m wide each way) gets lit windows on all four faces. There is one row per 3 m floor and one column per 2.6 m. About a third of the windows are lit: two tungsten shades plus the odd cool TV-blue one. Unlit windows are left out so the facade shows. Sheds, poles and day palettes get nothing.
- The windows are generated quads (no texture), batched into a few meshes (16k-vertex chunks for u16 indices). They're built once per world/seed and drawn after the landmarks, under the fog material.
- Checked headless with Paris at night (`TRYP_WIDX=16 TRYP_NIGHT=1`): 810 lit windows.
- Test: `city_windows_light_a_share_of_each_facade`. cargo test 103/103.

## Round 64: neon signs in Paris at night (#113)

- (Gone with the old Paris.) With NIGHT MODE on in Paris, the ten building-sized landmarks closest to the race line each carry a vertical blade sign. Each sign sticks 1.3 m out of the facade that faces the course, a little above half way up, so you see it head-on when flying down the street. A sign has a dark frame, a bright neon panel on each side (pink, cyan, green, yellow, violet) and a soft glow halo. One sign buzzes on and off.
- They're drawn as frustum-culled boxes after the landmarks. Daytime and other worlds are unchanged.
- No rain pass exists yet (#84), so the wet-ground reflection from the issue has nothing to hook into. It can follow once rain lands.
- Test: `neon_signs_hang_on_paris_facades_facing_the_course`. cargo test 104/104. Checked with a Paris night chase shot.

## Round 65: rain in Paris and Fjordland (#84)

- Rain falls in Paris and Fjordland, picked through the #35 weather hook (`rain_world`), so per-world selection stays in one place.
- Screen-space streaks: 320 slanted streaks falling at 900–1600 px/s.
- Wet ground: the ground tint is 20 % darker in rainy worlds (`RAIN_WET`).
- Soft rain bed: a synthesised 6 s loop (hiss, low rumble, droplet ticks) whose tail is cross-faded into its head so the seam is silent. It plays only in rainy worlds, fades in and out, and goes quiet in the menu and on pause.
- Tests: the loop is ≥ 4 s, the byte-rate is sample_rate × block_align, and the loop seam is smooth. Wet tint applies only to rainy worlds.

## Round 66: snow drifts in WinterMood (#111)

- In WinterMood, a white drift mound builds at the windward base of every standing obstacle and landmark. It grows over the first 60 s of each race and resets whenever the race restarts.
- Each drift is a 21-vertex elliptical mound. Its crest leans against the obstacle and its tail runs out upwind, sized to what it sits against. All drifts share one batched mesh, which is rebuilt in 30 growth steps and then stays static.
- Hook: TRYP_DRIFT_T=<seconds> pins the growth for headless shots.
- Test: drifts sit on the windward side, stay flat at t=0, grow with time, and fit u16 indices.

## Round 67: sun shafts through the AlpineRide pines (#85)

- In AlpineRide by day, up to 12 soft beams of light slant down the sun direction through the crowns of the nearest pines in front of the camera, out to 280 m. Each beam is a camera-facing ribbon that fades in at the canopy and out toward the ground, and it slowly breathes as if branches sway.
- Fake occlusion: the beams fade with view angle. They are strongest when you look toward the sun and gone when the sun is behind you. Distant beams widen and fade.
- Drawn with the glare's additive blend but depth-tested, so hills and trunks still hide them. Off at night, in every other world, and whenever the sun is higher than about 45 degrees.
- Test: gating by world, night, sun height and view direction; ribbon geometry fades at both ends; only trees get shafts.

## Round 68: terrain LOD beyond 600 m (#119)

- The static terrain mesh now decimates with distance: any 2x2 block of height cells whose four cell centres all sit beyond 600 m from the world origin is sampled at every second vertex and drawn as one quad instead of four, cutting the index count from 307200 to 143472 (-53%).
- The all-four-cells rule is what keeps the horizon solid: a block only goes coarse when it is entirely outside the ring, so no fine cell is left wedged against a coarse neighbour and no crack opens at the boundary.
- Cliff material follows the same rule (roughness is evaluated over the doubled cell), so the quarry walls decimate with the ground.
- Test: the coarse law (parity + all-four-cells) and a tiling law proving every cell is covered exactly once, coarse or fine.
## Round 68: harbour water shimmer (#82)

- Water slabs (the SanCarlo harbour, plus any other flat blue water slab, via `is_water`) get an animated surface. A vertex-coloured grid sits 3 cm above the slab top, with cells every 4 m and at most 48 per side.
- Each vertex's brightness comes from two crossed sine "normal maps" scrolling against each other, a slow third wave, and a sparse glint where the crests line up. Brightness stays within 0.82–1.18 of a slightly darkened base, so vertex colours never clip.
- The grid is rebuilt every frame, and only for slabs in view. It needs no shader or texture.
- Test: the grid fits u16, sits on the slab, changes over time, and brightness stays in range.

## Round 69: harbour boats in SanCarlo (#108)

- Three small blocky boats run their own elliptical loops on the biggest SanCarlo water slab at about 3.5 m/s, two in one direction and one the other way. Each has a coloured hull, a deck, a white cabin with a window, and a mast. They bob and rock gently on the swell, and are drawn 1.6x so they read from the course.
- Each boat trails a wake: a strip of quads along the last 5 s of its path, bright at the stern and widening and fading back into the water colour.
- Purely decorative: there's no collision, and they're frustum-culled.
- Test: boats stay inside the slab, move slowly and face their direction of travel. The wake fades from bright to water colour.

## Round 72: living forests (#215)

- Ages: trees now scatter in four ages, sapling (0.5x), young (0.75x), mature (1x) and overgrown (1.3x). The age comes from a stable per-position hash (`tree_age_at`), so the collision radius scales with it and stays honest.
- Silhouettes: one `tree_parts` list drives the cube draw, the leaf cards and the sun shafts.
  - Broadleaf: a tapered two-piece trunk with a branch, and a main crown plus three to five offset canopy volumes (more with age).
  - Pine: a tapered trunk and three to six stepped, slightly offset tiers. Snow worlds put snow caps on the tiers, and some older pines have a broken leader (a bare grey spike).
  - Palm: a leaning, ringed trunk, crossed fronds with drooping tips, coconuts, and a dead-frond skirt on older palms.
  - DeadTree: now a weathered snag, with silver wood, clinging dark bark, a splintered top and broken stubs.
- Materials: each species has its own bark tint (grey-brown, red-brown, tan rings, silver), with per-tree variation. Canopies are brighter on the sun side and darker on the shade side, and young foliage is brighter and yellower than old.
- Species mix: no world is a monoculture any more, and snags are at most one pick in six.
  - Alpine: mostly pines, the odd broadleaf, rare snags.
  - Rural: broadleaf-led with pines.
  - Desert and SanCarlo: palms.
  - Industrial and Quarry: mixed.
- Leaf cards (#184) now ride the canopy volumes. Shafts (#85) start from `canopy_center`. The #182 keep-outs are unchanged.
- Frame time in AlpineRide, race start to frame 600 on the headless box: 32.5 / 34.4 s against main's 29.8 / 32.3 s, about +7 %.
- Tests: mixed ages in the scatter, no monocultures, sparse snags, several silhouettes per species, layered canopies, parts inside the collider height. The WinterMood pine-only assertion became "pine-dominated".

## Round 73: Forges gets its own identity (#217, 1 of 9)

- Palette: a smoky amber sky, cinder-and-rust ground, dark slag rock, and a warm smoke haze of its own. Forges no longer shares its tint with CementFactory or IronMine.
- Landmarks:
  - A stack yard of three tall brick chimneys (34–46 m) with sooty caps, each over a furnace with a glowing mouth and a molten pit.
  - A blast furnace: a tapering rust shell, a gas main and a glowing tap hole, three hot-blast stoves and a stepped skip incline.
  - Three stepped slag heaps with molten runs down their tops.
- Course-side dressing every 80 m on alternating sides, 40 m off the line and well outside the 18 m keep-clear band: ladle cars on rail spurs glowing at the brim, ingot stacks on pallets, and pipe racks.
- Mood: about 110 embers drift up the screen and flicker, through the existing weather hook.
- Before/after shots (same hooks: chase cam at frame 400, top-down at frame 60) are in `docs/worlds/forges_*`. Race start to frame 400 took 21.9 s, against 22.3 s on main.
- Test: Forges' palette is unique among the nine worlds, chimneys and molten glow are present, and no dressing sits inside the keep-clear band.

## Round 74: IronMine gets its own identity (#217, 2 of 9)

- Palette: iron-oxide country, with a pale overcast sky, red ochre spoil ground, dark hematite rock and a dusty red haze of its own.
- Landmarks:
  - A 36 m braced lattice headframe in oxide red, with cross braces every 6 m, a raking back-leg, a sheave deck with two wheels, and a brick winder house beside it.
  - An ore bin on stilts, fed by a stepped conveyor gantry climbing from the pit.
  - Three stepped red spoil tips.
- Course-side dressing every 90 m on alternating sides, outside the keep-clear band: ore tubs on rail spurs, ore piles beside lamp-topped pit props, and timber drift sets.
- Mood: slow red ore dust drifts downwind through the weather hook.
- Before/after shots are in `docs/worlds/ironmine_*`. Race start to frame 400 took 21.0 s, against 21.1 s on main.
- Test: the palette is unique among the nine worlds, the headframe legs and spoil tips are present, and the race line stays clear.

## Round 75: spectate your best run (#44)

- S on the results card replays the saved best ghost under a free camera: orbit by default (arrows steer yaw and elevation, C swaps to a chase cam trailing the ghost), ESC or a click bails back to the menu.
- The replay loops: playback time wraps into the ghost's recorded range instead of freezing on the last frame, and the 6 s auto-restart holds while spectating.
- Headless hooks: TRYP_SPECTATE=frame enters spectate at that frame, TRYP_SPECTATE=frame:chase starts on the chase cam.
- Test: wrap law, chase trails behind and aims ahead, orbit radius/height/aim, None outside the recording. 135/135 release tests.

## Round 75: CementFactory gets its own identity (#217, 3 of 9)

- Palette: chalk and dust, with a milky sky, pale limestone ground, bright quarry faces and a milky haze of its own.
- Landmarks:
  - A 52 m preheater tower, an open frame with five decks of stacked cyclones.
  - A rotary kiln falling away from the tower on piers to a burner hood with a glowing port.
  - A stepped clinker dome and a covered conveyor bridge.
  - Two sets of terraced limestone benches.
- Course-side dressing every 85 m on alternating sides, outside the keep-clear band: cement bags on pallets, concrete pipe sections and orange mixer drums.
- Mood: big, faint puffs of cement dust hang and drift.
- Before/after shots are in `docs/worlds/cement_*`. Race start to frame 400 took 23.4 s, against 22.7 s on main.
- Test: the palette is unique among the nine worlds, the tower and benches are present, and the race line stays clear.

## Round 76: course-side furniture (#41)

- Sponsor banner poles and three-tyre stacks stand between every second gate, alternating sides and kinds, just outside the obstacle keep-clear band and seated on the terrain.
- Purely cosmetic: brushing a banner whips its cloth (the whip impulse feeds the banner wind law); brushing a tyre stack topples it one tyre at a time, each tyre starting 0.12 s after the one below and taking 0.5 s, rotating about the stack base toward the impact. No push-out, no damage; nothing spawns in freestyle.
- TRYP_FURNDBUG logs the placed pieces.
- Test: whip decay + topple stagger law, tyre offsets fall over toward the impact, placement law. 143/143 release tests.

## Round 77: MegaBando gets its own identity (#217, 4 of 9)

- Palette: a derelict mega-site gone back to nature, with a grey-green overcast sky, moss-and-weed ground, stained concrete rock and a damp green-grey haze.
- Landmarks:
  - The bando itself: a 4 x 3 column grid, four to five storeys tall, with slabs missing, a mossy top deck and rusty rebar stubs.
  - A water tower toppling toward the site, its legs stepping sideways as they rise.
  - Three stained concrete walls with bright graffiti panels.
- Course-side dressing every 75 m on alternating sides, outside the keep-clear band: rubble piles, burnt-out car shells, oil drums and broken chain-link fences.
- Mood: thistle seeds float across the view.
- Before/after shots are in `docs/worlds/megabando_*`. Race start to frame 400 took 21.2 s, against 22.2 s on main.
- Test: the palette is unique among the nine worlds, the skeleton columns and slabs are present, and the race line stays clear.

## Round 77: guided training course (#38)

- The HOME tab TRAINING row starts a guided quarry course: hover over the pad ahead, fly through the ring, complete one flip.
- Each step shows a cyan hint line with a step counter and completes on action; K skips; no timer; collisions are forgiving (obstacle hp set to infinity so nothing breaks); a mustard target ring marks the gate step; STEP DONE / TRAINING COMPLETE flash on completion.
- The hover zone+speed+hold law, the gate plane-crossing law and the clamped step advance are pure functions and unit-tested.
- TRYP_TRAIN reproduces the run headless. 147/147 release tests.

## Round 78: the CONNECT CONTROLLER screen is never a dead end (#229, seed item 3)

- Repro: start with no calibration file and no `TRYP_NOCAL`, on a machine with no `/dev/input/js*` node. The first-run screen selected GAME CONTROLLER, and ENTER walked into an axis check on a device that doesn't exist.
- Fix:
  - With no device present, SKIP is pre-selected, so ENTER goes straight into the game.
  - ESC on that screen also skips.
  - GAME or RADIO with no device now stays put, moves the cursor to SKIP and shows a hint instead of starting an empty axis check.
  - The screen says "or press ENTER on SKIP / ESC to fly with the keyboard".
- With a controller plugged in, the calibration walk is unchanged.
- Proof: the headless shot `docs/cal_no_device.jpg`, and the `cal229_tests` choice table (`cal_phase1_pick`).

## Round 78: VTX pass leaves the GL state in peace (#229 seed 1)

- With the analog VTX post pass on, the raw-GL pass used to leave unit 0 bound to a VTX texture with blend disabled, so the first 2D draw after the blit sampled the wrong texture unblended: the HUD rendered as solid white blocks under llvmpipe.
- The pass call site now saves the real unit-0 texture binding and the blend state before the pass and restores both after the blit. Depth test and cull stay as the pass left them on purpose: re-enabling them made the whole 2D HUD vanish, and the residual mismatch is harmless because the next 3D draw re-syncs those caches.
- Proof: TRYP_VTX=1 TRYP_VTXP=2 renders the HUD crisp with the pass active; the same shot before the fix showed white-block glyphs.

## Round 79: one prop-wash system per surface (#229, seed item 2)

(Replaced by `src/downwash.rs`, see "Rotor wash" at the end.)

Two prop-wash effects used to fire together over snow by accident: the
radial dust puffs from #34/#86 (which run on every surface) and the snow
spray bursts with their own swirl marks. `wash_kind(snow, over_water)` now
makes the choice explicit: dry snow runs the spray (and its swirl marks),
every other surface, including open water in a snow world, runs the puffs.
The older duplicate swirl marks were removed because the spray system draws
its own. `TRYP_WASH` still forces the spray anywhere for headless checks.
Tests: `washsel229_tests` (every world in worlds.json gets exactly one
system, chosen by its palette). 150/150 tests pass.

## Round 80: the HUD is a real FPV OSD (#21)

The telemetry stack now follows real FPV OSD conventions (Betaflight OSD
docs and guides: battery pack top left with the power readouts under it,
flight mode centred under the top element, altitude and speed in the
bottom corners, warnings centred). Battery + icon top left, V/c and A+RPM
under it, ARMED and the wind row below those; MODE/PROFILE centred under
the compass tape; ALT/SPD/ANG (plus race label, trick score and target when
live) in a bottom-left corner stack on a fixed 22 px pitch via
`osd_corner_row()`; the title demoted to a quiet bottom-centre tag; the
duplicate top-right RPM row deleted. Centre crosshair, horizon ladder, race
stack and minimap untouched. Tests: `osd21_tests`. 152/152 tests pass.

## Round 81: gate polylines as data (#2, PI half)

The packaged subLevels keep no per-checkpoint transforms, so the gate
line is derived from the shipped course family and posted as data:
`TRYP_GATEEXPORT=<path>` dumps every (world, course) at boot and
`data/gates/<World>.json` is committed (row = [x, y, z, yaw], gate 0 =
start gate, plus the ordered checkpoint-actor count parsed from each
packaged `DA_<World>_<Course>.uasset`). The consumer half swaps the
procedural line for the file when one exists.
## Round 80: demo autopilot no longer stalls at a gate (#229, seed item 4)

The seed-4 shot matrix (22 worlds x VTX presets 0-4 x day/night, 220
headless shots at frame 300) found no black frames, NaN geometry, missing
minimaps or panics. The one fault was the dev demo autopilot: at the low
frame rates of the VTX pass under llvmpipe it sometimes drifted onto the
start gate's plane, its heading to the gate centre became undefined, and it
spun in place inside the gate (race never started; 5 of the first 150 shots).
`Gate::demo_aim` now steers at a point 4 m past the opening while in front
of the gate, and if the quad ends up past the plane without the gate
counting, at a point 10 m back in front of it so it comes round again.
A full QuarryValley demo lap still clears every gate. Tests:
`demoaim229_tests`.

## Round 82: Fjordland gates sit on the island again (#229, seed item 4)

Second finding from the seed-4 shot matrix: every Fjordland race shot was
stuck before the start gate. The island dome that lifts Fjordland above its
sea slab (up to 46 m over the course centre) was added to the height field
only, so the gates, built at flat-world height, sat up to 40 m inside the
island and the course could not be flown. `island_dome(world, x, z)` is now
shared by the terrain and the race setup, which raises each gate by the
dome height under it. The demo now clears all 19 Fjordland gates.
Shot: docs/fjordland_gates_229.jpg. Tests: `fjordgates229_tests`.

Seed-4 matrix summary (22 worlds x VTX presets 0-4 x day/night, frame 300):
no black or white frames, no NaN geometry, no panics besides the expected
no-ALSA audio thread, and the minimap was present in every shot. The other
odd frames (a bright vertical streak, black bars near the lens) were the
camera brushing a gate post or course-side pole while the demo was slowed
by the VTX pass on llvmpipe, not render faults.

## Round 83: #217 shot pairs completed for the last five worlds

The #217 revamp had before/after pairs in `docs/worlds/` for Forges,
IronMine, CementFactory and MegaBando only. QuarryValley, AlpineRide,
WinterMood, Rudersdorf and Fjordland now have the same treatment: the
"before" build is `658f1f4~1` (before the all-worlds dressing upgrade),
the "after" build is current main, and both states of a pair share one
camera pose so the diff is honest.

(Rudersdorf's pair went with the old map.)

WinterMood and Rudersdorf ship top-pose pairs only: the low chase pose
renders at ~5 min/frame under llvmpipe on those two worlds (foliage SSS
and rail geometry), while the top pose completes in seconds.

The landmark-set half of the acceptance criterion is machine-checked by
`landmark_sets217_tests`: the nine #217 worlds must not produce identical
`build_landmarks` geometry lists, pairwise.

## Round 84: TRYP_FT frame-time probe (#217 acceptance harness)

`TRYP_FT=1` makes the main loop print the mean per-frame milliseconds over
the last 60 frames (`ft frame N ms X.X`). Added because the #217
pre/post-revamp frame-time acceptance check could not be resolved with
heartbeat frame counts on this box: same-binary variance spanned 1.7x (new)
to 26x (old) under llvmpipe, and one old-binary run never left pre-update so
its sample was menu render, not flight render. The comparable live-state
samples (new 80-81 frames/180 s vs old 81/180 s) agree within 1%, which is
consistent with the 10% claim but too noisy to prove it here. #217 stays open
for the human eyeball pass and a quiet-machine rerun with this probe.

## Round 85: TRYP_STATS structural frame-cost hook (#217 acceptance harness, round 2)

Wall-clock frame time on this box varies 1.7x-26x between runs of the same
binary (llvmpipe), which swamps the geometry effect of the map fixes, so
#217's acceptance check got a deterministic proxy instead: `TRYP_STATS=1`
prints draw calls / vertices / indices per frame after boot, counted in the
single post-frustum-cull funnel (`draw_mesh` in vendor-mq).

Old baseline 715a480 (pre-map-fix) vs current main, headless, same frames:
QuarryValley frame 12 = 214/144322/407328 old vs 226/213327/336474 new;
SanCarlo frame 3 = 423/472812/1350810 old vs 459/706099/1202352 new.
Net: +6-9% draw calls and +48% vertices but -11..-17% indices - the revamp
trades vertex setup for fewer triangles rasterized, which is the side that
matters on a fill-rate-bound real GPU. Same commit fixes two tests that the
pilot-station merge shipped failing (whoop mass floor, pad link-quality
rounding). #217 stays open only for the human eyeball pass.

## Round 86: the 1.87 msrv is real again (#260)

`Cargo.toml` declares `rust-version = "1.87"`, but the terrain LOD quad
sort used `slice::as_chunks_mut::<6>` - stabilised in 1.88 - so
`cargo +1.87.0 test` died with E0658 at the sort. The sort is now an index
permutation with the identical stable spatial ordering (and the same
remainder-tail behaviour as `as_chunks_mut`). Both toolchains checked:
1.87 reproduces the error before and compiles after; 1.100.1 builds with
zero warnings and 318/318 tests green. PR #264.

## Round 87: browser version reachable from the LAN when asked (#261)

`bosco-web` in docker-compose.yml published only on 127.0.0.1:8090, so a
NAS or home-server install could not be opened from another device without
editing the file. The bind address is now `${BOSCO_WEB_BIND:-127.0.0.1:8090}`:
the default stays local-only, and `BOSCO_WEB_BIND=0.0.0.0:8090` (or one LAN
address) opens it up. web/README.md documents it, plus how to put an HTTPS
reverse proxy or a `cloudflared` tunnel in front so `/ws` multiplayer works
over `wss://`. No game code changed.

## Motors (src/motors.rs)

A quad turns because its four motors pull unevenly, not by itself. The flight
controller compares the turn rate with what the sticks (or the angle mode) ask
for and shifts thrust from one side to the other; the motors need their time to
follow and the body has to be sped up and stopped again. Yaw comes from the
drag of the propellers and is weaker.

![Turn rate against throttle, and the motors in a roll](docs/pr/motors.jpg)

The green line is how the game flies; the orange one is the same quad without
airmode, for comparison.

- Turning needs throttle. From hover up a 5" rolls at 90 % of the full rate
  after 45 ms, a tiny whoop after 25 ms, the X-class after 130 ms. With less
  throttle the motors alone would take longer, and at none do next to nothing.
- In the air the flight controller raises the motors for that, so all of the
  steering is there without throttle too, as with Betaflight's airmode (on by
  default there). It comes on with the first throttle after take-off and goes
  off on the ground.
- At full throttle steering takes a little of the climb. An empty pack or
  cracked props weaken it. Disarmed, empty or crashed nothing steers.
- On the ground it stands on its feet: the sticks do nothing without throttle,
  and with enough of it the quad tips over an edge.
- Upside down on the ground: hold pitch or roll, and the motors
  flip it over in about a second ("turtle mode").

`cargo test --release motor_table -- --ignored --nocapture` prints the numbers.

## Rotor air (src/aero.rs)

What the air does to a quad acts on each propeller by itself, so whatever
reaches only some of them also tilts the quad. The planes only get their own
ground effect.

- Ground effect: the quad model of Sanchez-Cuevas et al. (2017), from the
  height of every propeller over ground, roofs, water or blocks. A quad of any
  size gets 15 % more thrust on the ground, 11 % at 2 propeller radii, 6 % at
  3, 2 % at 6 and nothing above 10. It fades with speed. Half over an edge the
  quad tilts off it, 2.5 times as much as with a real flight controller.
  Close under a roof it is drawn up. The cushion that softens landings is
  still there.
- Vortex ring: sinking at 0.5 to 1.5 times the induced velocity of a hover
  (8 m/s on the 5") costs up to 15 % thrust after half a second; real
  propellers lose 20 to 50 %. Flying off sideways ends it.
- Dirty air: after a fall the propellers shake the quad when the throttle
  comes up, by 1 to 3 degrees on small quads.
- 3 % more thrust when flying along.
- The wash of other quads is a round turbulent jet up to 15 m long that takes
  at most a quarter of the thrust; it trails behind a fast one.
- A plane less than a span above the ground has less induced drag and a little
  more lift.

`cargo test --release aero_table -- --ignored --nocapture` prints the numbers.

## Rotor wash (src/downwash.rs)

What the rotors blow about below them, in place of the grey cubes and the
separate snow spray. How much follows from the speed at which the wash reaches
the ground, so from thrust, propeller size and height: a hovering 5" starts at
about 4 m, tiny whoops hardly do anything.

- Dry ground: low streaks, dust in the colour of the ground and a few grains;
  most in the desert, little on concrete and asphalt, a trace on roofs.
- Snow: powder and flakes. Grass: blades and a little dust.
- Water: rings running outward, white water and spray.
- Grass and bushes bend away from the wash (vertex shader), not at the lowest
  foliage setting.
- Up to three other quads within 45 m of the camera do the same (one on LOW).
- POST EFFECTS sets the most particles: 90 on LOW, then 220, 360 and 420, all
  in one draw call.

`TRYP_WASH_LOW=0.3` pins the quad 0.3 m above ground, water or roof (1 means
1.2 m, 1.0 is 1 m), with `TRYP_AT=x,y,z` over that place.

## Maps that were taken out

Bardwell, 61RA, Disney and Festival are no longer in the game. The other maps
keep their number (`TRYP_WIDX` takes a number or a name; the old numbers 8, 15,
17 and 18 are the first map), the list is in `src/maps.rs`. On an older server
that is still on one of them the game says so and stays connected, to vote for
another map or to leave. Records and ghosts of these maps stay on the disk.

## What the maps are made of (src/facade.rs, src/backdrop.rs)

- **Buildings.** Every solid box gets a material by its colour and world and,
  if it is a building, windows of a kind that suits the place (homes, works,
  offices, ruins, castles, sheds, glass fronts, town houses). Frames, sills,
  doors, panes that mirror the sky, broken and boarded ones, dirt, rain
  streaks, rust and lit rooms at night are worked out in the shader and fade
  into an even tone far away. The boxes are the ones that are hit.
- **Backdrop.** Two ranges of hills or mountains with real relief, woods, rock
  and snow by country, lit when they are built; heaped clouds with a flat foot.
- **Trees.** Crowns of three builds, four tones of leaves, ragged side views
  for far away.
- `src/geometry_tests.rs` holds a hash of all solid shapes of every map and
  course (`src/geometry.in`): the looks may change, these may not.

`assets/surface/*.jpg` are cut from photo textures of ambientCG.com, licence
CC0 1.0 (public domain): Concrete036, Bricks097, CorrugatedSteel005,
Plaster007, Bricks112B (stone), Planks023A, Gravel041, Rock030. They were scaled
to 512 px, evened out and set to a common brightness.
