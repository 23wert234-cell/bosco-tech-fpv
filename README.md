# BOSCO TECH FPV

A free drone-flying game for Linux, written in Rust. Pick a map, sit on the start pad, and race through the glowing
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
- 24 aircraft: nineteen multirotors, from a 65 mm whoop to a 10" cinelifter, ten of
  them under 250 g ready to fly ([sizes and figures](docs/DRONES.md)), and five
  fixed-wing planes
- Screenshots, video recording and clips of the last moments, on any key or pad button
- Race mode (gates, timer, medals) and freestyle mode (trick scoring)
- Dogfights, online or against bots of four levels
- Five mini games, online or against bots: ribbon cutting, drone ball, goat
  herding, drift chase, dirt bikes
- A map editor, and custom games to keep, export and import as files
- First-person FPV camera plus chase camera; acro and angle flight
- A calibration screen at first launch for gamepads and FPV radios
- Synthesized menu music, propeller, wind, impacts and race signals

**Asset rights:** [Inventory and credits](docs/ASSETS.md), and [where the
game began](#where-the-game-began).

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
© Kartverket (Norway), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), data changed;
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

While you fly or watch a ghost, and for three minutes after that or after using a
controller in the menus, the game keeps the screen from dimming and locking
(`org.freedesktop.ScreenSaver` on Linux, which KDE Plasma, GNOME and hypridle
have; a wake lock in the browser). Minimised or closed it lets go at once.

## Uninstall

For an installation by `install.sh`, run `uninstall.sh`. It asks before it
deletes your own files (options, records, ghosts, profile, own maps, photos and
videos). By default, and where nobody can answer, they stay in
`~/.local/share/bosco-tech-fpv`, where a later install finds them again.
`--keep-saves` and `--delete-saves` answer beforehand, `--help` tells more.

For the AppImage, delete the file; your files stay in the folder named above.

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
looks for new versions every few hours; UPDATE CHECK in OPTIONS > CLIPS & UPDATES
turns that off.

After such an update start the game with `./target/release/bosco-tech-fpv`:
`cargo run` would compile it again. To compile the newest version yourself,
which takes many minutes, run `./update.sh`, or:

```sh
git pull
cargo run --release
```

Your settings (`options.json`) and controller calibration
(`controller.json`, and a `controller-….json` for each device) survive updates.

### First launch

The game asks what you fly with: GAMEPAD, FPV RADIO or SKIP (keyboard). Then
follow the arrows with the sticks, so that it knows which axis is which and
which way it goes, and lead both sticks round their edges. Begin with the
throttle of a radio all the way down; it may stay up after its arrow. BACKSPACE
goes back a page, and a controller that comes loose goes on where it was when
it is plugged in again. You can do it later: OPTIONS > CONTROLS > RECALIBRATE.
A new kind of controller is offered the same page once.

**Radios with EdgeTX or OpenTX** (RadioMaster, Jumper, FrSky and others): switch
the radio on, plug it in and choose USB JOYSTICK (HID) on its screen. In MODEL
SETUP > USB JOYSTICK the mode has to be CLASSIC; ADVANCED only sends the
channels that are set to AXIS there, and with none the game finds a radio
without sticks and says so. The first eight channels count, and the first four
have to be the sticks. Without a calibration they are taken as aileron,
elevator, throttle and rudder. There is no thrust until the throttle was all the
way down once. Of several controllers one steers: the one you last took hold of
in the menu, never another one in flight.

### Menus and settings

![OPTIONS before and now](docs/pr/menus.jpg)

The tabs are at the top, what they have is at the left, and its rows are beside
it. The line at the bottom says what the picked row does.

| Tab | |
|---|---|
| HOME | QUICK RACE, TRAINING, WHAT'S NEW, UPDATE |
| SOLO | FREESTYLE, PLACE TO START, RACE, RANDOM RACE, RANKED, GHOSTS, DOGFIGHT, MINI GAMES, CUSTOM GAMES |
| MULTIPLAYER | the five servers, PILOT NAME, SERVER ADDRESS |
| DRONE | GARAGE, DOGFIGHT LOADOUT, KAMIKAZE LOADOUT |
| CREATE | MAP EDITOR, TRACK EDITOR |
| OPTIONS | PICTURE, CAMERA & GOGGLES, SOUND, CONTROLS, SCREEN & TEXT, FLIGHT & CRASHES, WORLD, CLIPS & UPDATES |

| | Row | Change | Open | Back | Next tab | Next page of settings |
|---|---|---|---|---|---|---|
| Keyboard | W S, up down | A D, left right | Enter | Esc | Tab | Q E |
| Mouse | click, wheel | click; `<` goes back | click | click at the left | click | click at the left |
| Gamepad | left stick or cross, up down | left right | A | B | shoulder buttons | |
| Radio | pitch | roll | yaw right | yaw left | | |

While you fly on a server the sticks go on flying behind the menu; there only
the buttons and the cross of a gamepad work in it. Settings are kept in
`options.json` next to the game.

### Landing

A quad stands on the ends of its four arms, a whoop on the ducts round its
props, and it lands the same way on grass, rock, roofs and decks:

- Below about 1 m/s it settles. From 1 to 3 m/s it takes a few small hops, on
  grass, sand and snow hardly any.
- Tilted, it touches with one edge first and turns down onto its feet.
- Fast and flat it slides until friction has stopped it: from 15 m/s about 18 m on
  concrete, 14 m on grass.
- Fast and nose down it slides on hard ground; on grass, sand and snow the front
  digs in and it goes over. If it ends up on its back, turtle mode turns it over.

What counts as a crash has not changed.

![Three landings on gravel: flat, fast and nose down](docs/pr/landing.jpg)

### Place to start

![The map from above with the chosen place, and the flight that starts there](docs/pr/spawn.jpg)

In freestyle, in the training and on custom maps a flight can start anywhere on
the map, not only on the pad. SOLO > PLACE TO START picks a map and the place
before the flight; PLACE TO START on the pause screen (`P`) does it on the way.

The map is seen from above. A click or a tap picks the place, dragging moves the
map, the wheel or two fingers zoom.

| | Place | Direction | Zoom | Fly / back |
|---|---|---|---|---|
| Mouse | click | hold the right button | wheel | the buttons |
| Keyboard | W A S D, arrows | Q, E | + -, page up / down | Enter / Esc |
| Gamepad | right stick | left stick, sideways | shoulder buttons | A / B |
| Phone | tap | < TURN > | two fingers, - + | the buttons |

- START HERE (`H`) takes the drone's own place, BACK TO THE PAD (`P`) the pad.
- A flight starts on the ground or on a flat roof, never in water, a wall, a tree
  or outside the map: if there is no room, the nearest free place is taken and
  shown. Aeroplanes also need a free way for their launch.
- Every map keeps its place, in `starts.json`. The way back after a crash and RTH
  lead there too.
- It works on freestyle servers. Races, challenges, ranked flights and all combat
  keep their own starts, so times and records mean what they did.

### After a crash

A quad stays where it falls, as in reality, and the clock runs on:

1. Throttle down. Until then the motors stay off.
2. If it lies on its back, push the roll or pitch stick: the motors turn it over.
3. Take off again. There is no other penalty than the time that took.

If it is stuck, or you don't want to, hold BACKSPACE (left shoulder button on a
gamepad, START on a touch screen, or throttle down and full yaw on any
controller or radio) to go back to the start pad, or to your
[place to start](#place-to-start). Gates you passed stay passed
and the clock runs on. In a race it costs 2 s, and if the next gate is nearer to
the pad than to you, also the time for the metres saved at 8 m/s, so that a crash
is never a short cut. The price is on the screen: BACK TO START +7.4 s. The key
and the button can be changed in OPTIONS > CONTROLS. This happens by itself only if the quad is lost in
water or falls out of the world. Aeroplanes can't take off from a wreck and always go back to
their launch, for the same price.

OPTIONS > FLIGHT & CRASHES > AFTER A CRASH: QUICK puts you back into the air at the
last gate for 2 s, as earlier versions did. Races online are REAL for everybody,
whatever is chosen; Freestyle online is as you choose. A light crash (below 10 m/s into
what is hit, where no prop cracks) holds you up in neither: REAL lets you fly on or turn over at
once, QUICK puts you back at the gate at once and adds the 1.5 s of a crash to its 2 s on the clock, so a race
takes as long as before. The third within a few seconds is a normal crash, and so is
every one of an aeroplane. Dogfight and Kamikaze always have
their own respawn.

CRASH REPLAY, the row below it, shows a crash from outside. OFF keeps your own view, FPV or
chase; everything else, the time it takes too, is the same. It has nothing to do with
SAVE CLIP, the key that saves the last moments as a video.

### Graphics settings

On a Linux laptop with built-in graphics and an NVIDIA card (NVIDIA's own
driver) the game uses the NVIDIA card. GRAPHICS CARD at the end of VIDEO
SETTINGS switches to POWER SAVING, the built-in one, from the next start on,
and shows the card in use. If you set `__NV_PRIME_RENDER_OFFLOAD`,
`__GLX_VENDOR_LIBRARY_NAME` or `DRI_PRIME` yourself, nothing is changed.

![The campus before and after](docs/pr/light-campus.jpg)

**LIGHTING** sets light, shadows, reflections and surfaces: LOW is the old
look, MEDIUM the default, HIGH and ULTRA are for strong cards. If the game runs
too slowly it goes down a step and says so, and comes back at the start of a map
when there is plenty of room; LOWER IF SLOW turns that off.
`cargo run --release -- --benchmark` measures every step on your machine in
about a minute and writes `benchmark.txt`. The website keeps the old look.
[More on the light](docs/LIGHT.md).

**VSYNC** (ON by default) shows each frame with a refresh of the screen: no
tearing, less heat, and never more frames than the screen has. OFF shows what
your computer can really do, up to MAX FPS, and may tear. It works at once.
Under Wayland the desktop may hold the screen's rate anyway, mainly in full
screen with NVIDIA drivers before 545. On the website the browser decides.
[Picture](docs/pr/vsync.jpg).

OPTIONS > PICTURE has presets and separate rows, so you can trade looks for frame
rate one thing at a time. The nature rows are:

- **TREES** (LOW to ULTRA): detail and distance of trees and bushes.
- **GRASS** (OFF to ULTRA): how much grass is drawn, and how far out.
- **WATER** (LOW to HIGH): waves, reflections and shoreline foam.

Water is not solid: a drone that goes in is lost, and you start again from the
last gate or the pad.

### Explosions

OPTIONS > WORLD sets how a Kamikaze explosion looks and sounds. The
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
- **EXPLOSION PARTICLES** (LOW to ULTRA), in OPTIONS > PICTURE: fewer are
  faster. The presets there set it too.
- **REDUCED FLASHES**, in OPTIONS > SCREEN & TEXT: light swells instead of flashing. Even without it there
  are never more than three flashes a second.

The types live in `src/boom.rs`. Nothing passes 6000 particles or lets smoke
cover the picture more than 17 times (ULTRA; 3500 and 11 on HIGH). What each
type costs:
`cargo test --release cost_table -- --ignored --nocapture`.

## Map editor and custom games

![The map editor](docs/pr/editor.jpg)

CREATE > MAP EDITOR > NEW MAP: choose a landscape, click gates onto the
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
- **AUTO SHOOT**: while an FPV radio steers, the guns fire by themselves when they point
  at an opponent who is in range, in sight and can be hit. AUTO stands beside the heat
  of the guns then. It doesn't help you aim: you point the drone, and the spread is the
  same. It waits 0.15 s before a burst, pauses before the guns lock, and holds fire
  while you are protected. In tests on the same flights it did about the damage of a
  pilot with a button. OPTIONS > CONTROLS > AUTO SHOOT switches it off. With a gamepad,
  keys or touch sticks you shoot yourself.
- The fire button works beside it. On a radio it may be a switch: one that is left on
  fires until the guns lock, and again only after it was off. The same goes for one
  that is on when you start or come back.
- After a respawn you are protected for 3 seconds in the air, until your first
  shot. If you crash or leave with damage, the pilot who hit you
  last gets the kill, however long ago that was.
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

**Kamikaze online.** A round lasts 8 minutes: 3 points for a pilot, 1 for a vehicle or target bot.
Then there are 12 s of results, and the map with the most votes, without craters. A ram
counts for what you had on your screen, on a slow line too, and if two blow up into each other
both get the points. For 3 s after leaving the starting place nobody can be caught. Every
vehicle is at the same place for all players, also when it flees.

**Kamikaze Front.** MULTIPLAYER > KAMIKAZE: FRONT, or SOLO > KAMIKAZE FRONT against bots;
everybody against everybody is KAMIKAZE: CLASSIC. Two invented sides, BLUE (circle) and
ORANGE (triangle), all crews are machines. Destroy the posts, jammers, carriers and trucks of the
others to push the line towards them, within 9 minutes. Each attack costs a drone, trucks bring new
ones. On the ground pick the next one with `1` `2`, the blast button, or the roll stick while the
throttle is down: RADIO is fast, but its picture breaks up far out, behind hills and near jammers;
FIBRE can't be jammed, but is slower, has 600 m and tears when it is pulled around too many corners.
Nets and cages hold a blast, their backs are open. With REDUCED FLASHES on (OPTIONS) the static of a weak link neither flickers nor jumps, and no
warning blinks. All
rules: [docs/FRONT.md](docs/FRONT.md).

![Kamikaze before, and the Front: under a net, next to a jammer, a supply truck, trenches, the end of a round](docs/pr/front.jpg)

**Loadout.** DRONE > DOGFIGHT LOADOUT (or the last row of SOLO > DOGFIGHT) keeps an
aircraft of its own for Dogfight, KAMIKAZE LOADOUT another for Kamikaze. USE GARAGE DRONE, the
default, flies the one from DRONE > GARAGE; with OWN DRONE the rows of the garage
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
| `MP_FRONT_BOTS` | Front: bots fill both sides up to so many pilots together, 12 unless set, 0 for none |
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
`BOSCO_MP_HOST` (or `BOSCO_MP_HOST_RACING`, `_FREESTYLE`, `_KAMIKAZE`,
`_DOGFIGHT`, `_MINIGAMES`) overrides the address and `BOSCO_MP=0..5` joins at start.
`BOSCO_SOLO=3:HARD:ParisSeine` starts a fight against bots, with the name of an arena
(`BOSCO_SOLO=5:HARD:TheCage`) a mini game.

## Developer notes

Building in a minimal container needs the X11/GL/Xkb libraries at *runtime*
only (they are dlopen-ed, absent from `ldd`), plus a real `libasound.so` at
build time. Verified runtime set on Debian bookworm: `libx11-6 libgl1
libglx-mesa0 libasound2 libxkbcommon0 libxi6 libxcursor1 libxinerama1
libxrandr2 libxss1`; with only the first four you get
`LibraryNotFound(DlOpenError("libxkbcommon.so.0.0.0.0"))`.

Headless verification runs the game in a throwaway debian:bookworm container
(`/data/agent-home/shotbox/ctx/`, docker compose) with Xvfb on `:99`; the game
writes a png via `BOSCO_SHOT=<path>` + `BOSCO_SHOT_FRAME=<n>`. Headless has no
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
  Wind: CALM (0.1 m/s), LIGHT AIR (0.9), LIGHT BREEZE (2.0, as set at first),
  FRESH BREEZE (9.4). Rates, from quick to slow: RAPID, SPORT (as set at
  first), NEUTRAL, CRUISE, CINEMA, TRAINER.
- `Esc` pauses in flight. The keys of the menus are [above](#menus-and-settings).

### Flying the wings

The five fixed-wing planes (DRONE > GARAGE) use the same sticks, but they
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
style of Airbus cockpits: COCKPIT ALARMS in OPTIONS > SOUND (`BOEING`, `AIRBUS`
or `OFF`), with a VOLUME of their own. Changing a row plays a sample.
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

Set your own keys or pad buttons in OPTIONS > CONTROLS; only the
guns have a pad button at first. `F10` needs SAVE CLIP switched on in OPTIONS > CLIPS & UPDATES. It is
off by default because it keeps recording while you fly. Videos are AVI files,
or MP4 if `ffmpeg` is installed, and have no sound.

## Dev hooks (env)

Environment variables, on the website also in the address (`?BOSCO_WIDX=3`).
Until the end of 2026 they began with `TRYP_`; the old names still work.

- `BOSCO_DEMO=1` — gate-steering autopilot flies the whole course.
- `BOSCO_SHOT=<path>` + `BOSCO_SHOT_FRAME=<n>` — capture frame n to png.
- `BOSCO_SHOT_ON_FINISH=<path>` — capture the finish frame.
- `BOSCO_WARP=<s>` — force finished with race_t = s (medal ladder checks).
- `BOSCO_GATESHOT=<i>` — park in front of gate i for shape verification.
- `BOSCO_PICK=1` — with `BOSCO_AUTOSTART=1 BOSCO_MODE=1`: PLACE TO START before the flight.
- `BOSCO_NOVSYNC=1` — never wait for the screen, whatever VSYNC says.
- `BOSCO_SINGLE_THREAD=1` — no separate render thread (Linux/X11 uses one).
- `BOSCO_CHASE=1` — chase cam.
- `BOSCO_WIDX=<n>` — start on world n. `BOSCO_AUTOSTART=1` — skip the menu.
- `BOSCO_MAP=<file.bosco>` — fly this map, with `BOSCO_EDIT=1` in the editor;
  `BOSCO_MAP=create` — the page for a new map.
- `BOSCO_SIZE=<ui>,<osd>` — UI SIZE and OSD SIZE in percent, 0 is AUTO
  ([docs/UI_SIZE.md](docs/UI_SIZE.md))
- `BOSCO_CLASS=<n>` — fly aircraft n (9 to 13 are the wings, 14 to 23 the
  quads that came later; numbers in [docs/DRONES.md](docs/DRONES.md)).
- `BOSCO_WATER_DROP=<tick>` — drop the drone into the deepest water of the map.
- `BOSCO_BOOM=<type>[,<count>[,<x>,<z>]]` — a full Kamikaze explosion at tick
  `BOSCO_BLAST_AT=<tick>`, `x` and `z` metres from the pad (0,-40), several of
  them 14 m apart. Types are 0 to 8 in the order of the table above, 255 is
  RANDOM. `BOSCO_BOOM_SIZE=<0..3>` and `BOSCO_BOOM_PARTS=<0..3>` replace the
  size and particle settings. Their rows are `BOSCO_MENUSUB=12`.
- `BOSCO_SOLO=FRONT:<bots>:<level>:<map>` starts a Front. `BOSCO_DEMO=1` (fibre) or `2` (radio) flies
  it by itself, `BOSCO_CAM=front:<n>` looks at thing n, `BOSCO_RUSH=<n>` lets a round pass faster,
  `BOSCO_SHOT_ON_FINISH=<file>` takes the page at its end.
- `BOSCO_TAB=<n>`, `BOSCO_MENUSUB=<n>` — the tab and the page the menu begins
  with. Tabs have the numbers they always had: 0 HOME, 1 SOLO, 2 MULTIPLAYER,
  3 CREATE, 4 OPTIONS, and 5 is DRONE. The pages are in `src/pages.rs`.
- `tools/render_maps.sh [world...]` — take the pictures of the maps in the menus,
  `assets/previews/<world>.jpg`; a new map gets a line with its view in there.
- `tools/render_drones.sh` — render every aircraft to `docs/drones` (needs Xvfb
  and an up-to-date release build). The models come from the build123d scripts
  in `tools/cad`.

## Development notes

From the first days of the game, newest first. Much has changed since; what came later is in the rounds below and in `docs/`.

- Analog VTX rework (user report): the glitch overlay was one thin rolling
  line; it is now a real 5.8 GHz analogue look - per-frame grain that
  thickens as the link degrades, a haze wash that lifts the blacks, rainbow
  fringed horizontal tear bands and a rolling sync stripe, plus momentary
  dropouts. Signal falls with distance from the pad, so the picture degrades
  towards the far end of the course and snaps back on the way home.
- Flight feel pass: static thrust-to-weight 2.8:1 -> 3.8:1 (WOT punch ~2.2 g
  net instead of ~1.5 g, hover still ~64% throttle), the pitch stall cue
  rebalanced so inverted flight holds like a real rate-mode quad, and ground
  friction made frame-rate independent so the landing slide is the same on
  60 Hz and 144 Hz screens. Probe tests pin all three.
- Terrain realism (PR #165): every map heightfield now sums three value-noise octaves (167/71/33 m) on top of the old sine base, steep faces blend the ground tint into the cliff rock colour using the baked normals, and a per-vertex speckle breaks up the flat floor tint. Maps stopped reading as one big sine wave under a flat colour.
- Trick naming (issue #95): full rotations are tracked as world-frame
  quaternion deltas (Drone::euler clamps pitch to +-90 deg, so euler
  samples cannot see a loop past halfway). 360 about pitch names
  BACKFLIP/FRONTFLIP by sign, about roll AILERON ROLL, about yaw HATY;
  the name flashes at completion, the trick adds to the trick score, and
  a clean touchdown banks a 0.5 style bonus. BOSCO_TRICK=1 ramps pitch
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
- Race/freestyle map split: the FREESTYLE row and SELECT MAP now open
  two separate map lists (FREE_WORLDS = the four spot maps plus the
  real-location worlds; everything else races). Picking a freestyle world
  flies straight into a freestyle session; race entry points (QUICK RACE,
  RANKED, row defaults) stay on the racing side.
- Fjordland: new freestyle-only map. Sea slab around the island (deep
  pits flood into inlets), steep dark-rock fjord walls, green grass,
  shore-side boathouse and boats; listed on the freestyle side only.
- Ground collision follows the heightfield: the ground-contact and
  ground-effect code used to clamp terrain height at 0.0, so pits, ravines
  and valley floors had an invisible floor at spawn height. All four
  sites now use the raw heightfield height (PR #146).
- Freestyle is timer- and DQ-free: the 3-2-1 countdown, the race-clock hold
  and the box around the map only apply to racing sessions.
  Freestyle restarts (R, auto-restart, post-DQ) go live immediately and
  flying anywhere over the open terrain is legal (PR #148).
- Music ducking (issue #116): the music bed dips ~6 dB for 1.5 s after a
  crash or the finish flag so the one-shot stack and the finish sting read
  clearly, then ramps back up over 0.35 s (0.08 s attack). Triggered at
  the crash-stack and the finish-transition sites; PR #130.
- Impact panning (issue #115): the crash stack now localises - the thud,
  crash and camera-break one-shots load as five pre-panned stereo variants
  each (L80/L40/C/R40/R80, equal-power), generated offline, and the game picks the slot by the hit normal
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
  event; `ui_hover` and `ui_click` stay in the pools. PR #136.
- Start-gate trigger (#23): the match is held until the drone crosses gate 0
  (the only gate checked while held; crossing latches the clock, HUD shows
  CROSS THE START GATE). `on_pad` pins the drone to the pad until GO. Course
  lines now start at x 0 so the start gate sits straight ahead of the spawn on
  every world. `BOSCO_COUNT0=1` skips the hold for headless shots. PR #53.
- Freestyle + real menu rows: every world's course list leads with
  FREESTYLE (free flight, no gates/countdown, trick score from attitude
  change, 0-gate finish guard); SOLO tab gained FREESTYLE; RANKED is the
  ghost-duel label; HOME/MULTI
  info screens and a JOIN SESSION ghost-duel list replaced rows that only
  launched races; CREATION tab is a track editor (gate shapes, target time,
  test fly) persisted to custom_course.json. PR #47.
- INVERT PITCH is on by default and flips the AIRFRAME response only: the
  stick overlay keeps drawing the physical stick direction, so the overlay
  never shows a stick moving opposite to the hands.
- Round-16 playtest residuals, three fixes: (a) the calibration bar panels
  now rewire mis-wired sticks - per-axis travel from rest (`cal_act`) is
  tracked and if either of a panel's default axes stays silent the panel
  pair is replaced by the most active axes of the same candidate pool
  (gamepad left {0,1,4,5}, right {2,3,6,7}; radio {0..3}), so a pad whose
  right stick sits on unexpected axes calibrates and flies correctly;
  (b) the propeller loop mix went noise-forward (hiss 0.55→0.80, blade-pass
  tones 0.34→0.16, AM depth 0.15→0.06) because the tonal partials were the
  "ringing" heard whenever the throttle moved; (c) `BOSCO_DBGAXES=1` prints
  raw + normalised stick readings once a second so a misbehaving pad can be
  reported with exact numbers. Verified: headless render byte-identical to
  the round-15 shot (no pad in the sandbox, so the default pair path).
- Drawcall capacity (the long-standing "heightfield invisible from above"
  bug): macroquad clamps every `geometry()` call to `draw_call_vertex_capacity`
  (default 10000) and `draw_call_index_capacity` (default 5000) and only warns
  on the clamp (vendor-mq/src/quad_gl.rs geometry()). The 25921-vertex /
  283056-index terrain silently lost everything past index 5000. `conf()` now
  sets 65536 / 524288. Any future big mesh needs this in mind.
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
- Calibration UX round 5: the sweeps now show a controller glyph - two stick
  circles with live dots (gamepad: L=axes 0/1, R=2/3; radio Mode 2: R=0/1,
  L=2/3) plus trigger slots - so it is visible which stick moves which axis,
  and a per-axis coverage checklist (travel from the sweep-start rest point
  relative to the group's largest travel) showing what is left to cover; a
  step auto-advances once every axis in it is >=95% covered, or ENTER skips.
  BOSCO_CALPH / BOSCO_CALKIND env hooks jump into a phase for headless shots.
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
  5 mapping; BOSCO_CALPH clamps to 5.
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
    BOSCO_CALPH clamps to 6; BOSCO_CALHOLD=1 pins phase 5 for screenshots.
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
- Dust devils (issue #112): two or three rotating, tapering columns of
  stacked alpha quads wander the far desert floor, drifting with the WIND
  preset and wrapping inside the basin. The visibility law took two rounds
  of headless screenshots to get right: a `BOSCO_DUSTPROBE=1` red column at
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
  BOSCO_WARP runs never write a file.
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
  repeat size in metres. The table is set from the physical size of what each texture shows
  (512 px per repeat, texels/m = 512 / tile):

  | world | tile (m) | texels/m | texture shows |
  |---|---|---|---|
  | DriftYard | 8 | 64 | asphalt, concrete slabs |
  | the meadow of the mini games | 65 | 8 | foliage atlas, wrong texture (unchanged) |
  | fallback grass/snow | 8 | 32 (256 px) | |

- Before/after sheet (Alpine, Paris, Forges, on the pad and in flight):
  grass, asphalt and cobbles now read at their real scale instead of
  streaks.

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
  `pal.sun`. `BOSCO_LOOKSUN=1` aims the camera at the sun for checks.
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
- The demo autopilot still flies all 26 gates with no crash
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
- `BOSCO_CRASH_AT=<tick>[,<m/s>]` slams the drone into the ground for headless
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
- Demo: still finishes all 26 gates, but in 117.8 s instead
  of 86.8 s. The autopilot does not correct for gusts and sometimes
  grinds along a post before it gets through.
- Tests: gusts are zero with WIND off, a ridge gusts >2x a street, gusts
  are weaker near the ground and stay under 6 m/s^2; an empty pack cuts
  the motors at full stick and the quad comes down; draw grows with
  throttle.
- `AUDIO_LEVELS` has six steps down to 10% (default 80%); every sound is
  normalized by its RMS, not its peak.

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

- OPTIONS row 13 COLOURBLIND (RECALIBRATE moves to row 14). Saved as `Opts.cb_gates` with `#[serde(default)]`, so old options.json files load with it off. BOSCO_CB=1 forces it on for headless shots.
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

- (Quads: now as under "Stick, motors and battery" below.) The pack voltage follows the load with a 0.35 s lag (`PACK_V_TAU`), so it dips on a punch and visibly recovers at idle. Thrust already scales with volts², so the sag is felt as well as shown.
- `low_battery_limits(soc)`: below 20 % charge, the rpm ceiling falls linearly to 55 % of the throttle range and spool-up gets up to 1.8x slower, so full throttle goes soft before the pack dies. An empty pack still cuts the motors (#39).
- OSD battery line: `BAT 23.1V 94%  3:25`, with pack volts from the sag model and time left at the 4 s averaged draw.
- Test `tired_pack_sags_recovers_and_softens_full_throttle`.

## Round 41: next-gate ground chevrons (#78)

- `gate_chevrons(gate, terrain, from)`: three V marks on the ground 4, 7 and 10 m before a gate, pointing through it along the direction of travel (+normal, the same side as the crossing test). They fade in from 150 m to 110 m.
- Drawn for the next three gates while racing. Each mark is two flat arms under a model matrix (gate heading, then ±0.65 rad per arm), in the next-gate marker colour, so colour-blind mode turns them orange too. Frustum-culled.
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
- Checked with a red/blue debug tint that the mark lands where the drone hit (BOSCO_CRASH_AT=150, shot at 162).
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
- The target is rebuilt when the window size or the scale changes. Headless hook: `BOSCO_RSCALE=<0|1|2>`.
- Test: `render_scale_sizes_and_old_options_default_to_native` (76/76 pass).

## Round 52: challenge medals (#99)

- Every challenge in `data/worlds.json` now carries a `challenge_targets` entry (name -> gold-tier seconds, generated per challenge: per-world base plus a name-hash jitter, 35-90 s). Older worlds without the key load an empty map and medall on the global ladder as before.
- `chal_medal()` awards bronze at the target, silver at 90 %, gold at 80 %; a run slower than the target medalls "NO MEDAL" on the finish card. Challenge courses medall on their target; races keep the DA_QuarryValley_SimpleLine ladder.
- The menu tags challenge rows with the medal the best ghost time earned against the target (gold/silver/bronze coloured), so a set ghost shows as [GOLD]/[SILVER]/[BRONZE] beside the name.
- Tests: `chal_medal_tiers_are_bronze_silver_gold`, `target_for_resolves_challenge_keys_only`, `every_challenge_carries_a_plausible_target` (80/80 pass).

## Round 53: photo mode (#97)

- F2 in flight toggles photo mode. The sim freezes (no race clock, no gates, no scoring, motor and wind sound muted), the HUD disappears, and a free camera starts where the view was.
- Controls: WASD move level, Q/E sink/rise, Shift moves fast, arrows or right-mouse drag look. The camera stays above the ground. ESC or F2 leaves, and the throttle is restored to what it was.
- In a race on a server there is no photo mode from the countdown until you have finished or the race is over; it ends by itself when a race starts.
- Enter or F12 saves the clean frame (no HUD, no hint) to `data/photos/YYYY-MM-DD_HHMMSS.png` (UTC), followed by a white shutter flash. data/photos/ is gitignored.
- Headless hooks: `BOSCO_PHOTO=1` starts in photo mode, `BOSCO_PHOTO_SNAP=<frame>` takes a photo on that frame.
- Test: `photo_camera_moves_level_and_names_files_by_time` (81/81 pass).

## Round 54: photo ceiling clamp (#97)

- Photo-mode free cameras are clamped by `photo_ceil()`: a hand's width above the ground (the floor margin round 53 already had) up to `PHOTO_CEIL_M = 600.0`, above the cloud layer where there is nothing to photograph.
- Tests: `photo97_ceiling_tests` covers the `photo_dir` attitude signs, the entry yaw/pitch roundtrip, level-heading flight, and the two-way clamp (85/85 pass).

## Round 55: screen readback without get_screen_data (#177)

- The photo snap and the BOSCO_SHOT / BOSCO_SHOT_ON_FINISH hooks now read the window with `read_screen()`, a plain `glReadPixels` call. They no longer use macroquad's `get_screen_data()`.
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
- `BOSCO_CAMPOS`/`BOSCO_CAMTGT` park the camera for close-up geometry checks; the verification shots are `out/gate181{a,b,c,f}.png`.
## Round 58: water you can splash through (#183)

- A landmark counts as water when it's a flat slab (at most 2 m tall, at least 10 m wide) and clearly blue. That covers the harbour, inlet, lake, oasis, Seine, river and pool. The frozen pond is pale, so it stays ice. The surface height is the slab's exact top.
- Crossing the surface in either direction throws a crown of droplets (more and faster for a faster crossing; they fall under gravity and fade) and plays a synthesised splash: a hiss, a falling plunk and a short bubbly tail. The splash is louder at speed.
- While under the surface the quad gets exponential drag, 1.6/s horizontal and 2.4/s vertical, so it slows visibly on the HUD speed. Water is never solid. A restart teleport out of the water doesn't count as a crossing.
- Headless hook: `BOSCO_WATER_DROP=<tick>` drops the quad into the deepest visible water. In the AlpineRide lake the log shows entry at 14 m/s and exit at 11 m/s.
- Test: `water_slabs_splash_and_drag_but_are_not_solid`. cargo test 92/92.

## Round 59: ground stops reading as one repeating pattern (#180)

- New `ground_uv`: the ground texture is turned off the grid axes (17 deg, or 35 deg in snow worlds), then bent by two octaves of value-noise domain warp (~70 m and ~28 m). Rows of repeats curve and change direction instead of running in straight lines across the basin. Neighbouring vertices stay close in UV, so there's no tearing between cells.
- Snow worlds: the snow texture was decoded from a road and carries tyre strips at u 0.19–0.34 and 0.69–0.84. Its u is now folded with a continuous triangle wave into the clean band 0.37–0.63, so only plain snow grain is ever sampled. The strips are gone from the snowfield, and the worn course ribbon keeps its tracks.
- New `ground_shade`: broad ~80 m light/dark patches in every world, plus long wind-drift bands in snow, stretched along the wind direction. Shade only darkens (0.82–1.0), because vertex colours clamp.
- Per-world textures, tile sizes and the course ribbon are unchanged. Checked with a WinterMood FPV shot (no strips), a WinterMood top-down before/after and a QuarryValley top-down.
- Test: `ground_uv_breaks_the_grid_and_snow_avoids_the_strips`. cargo test 93/93.

## Round 60: gate bands and flags (#77)

- A 128x16 strip of coloured bands on the frame bars through `bar3d`'s texture slot, and a flag on each post, facing the direction of travel.
- The fog shader multiplies vertex colour x texture, so the colour-blind flown/next feedback survives as a tint on top (`frame_tint`).
- `BOSCO_GATECAM=n[,dist]` parks the camera in front of gate n (default 14 m) so the colours can be checked at distance and up close.

## Round 61: scatter lands on the map (follow-up to #184)

- **Bug fix, big visible change.** `build_obstacles`, `build_freestyle` (scattered clusters) and `ground_foliage` scaled a 24-bit xorshift value by `3.0518e-5`, which is a 15-bit scale. Their "0..1" was really 0..512, so almost every tree, boulder, barrier and crate, the scattered freestyle clusters and most ground foliage landed hundreds of km off the map. AlpineRide had 1 pine in reach. Now it's 0..1, and the worlds get the forests, rock fields and clusters their profiles asked for (AlpineRide: ~410 pines carrying the #194 leaf cards). The race-line keep-out and the #182 water/structure keep-outs still apply. The demo lap through AlpineRide hits no obstacles.
- main had 2 failing tests from #194. `ground_foliage_stays_off_the_race_line_and_in_the_keep_outs` passes now that the foliage lands where the keep-outs are. `foliage_mesh_is_two_sided_and_deterministic` expected 6 indices per card, but `add_card` indexes each quad in both windings (12). The assertion is corrected.
- New test `foliage_fits_u16_indices_in_every_world`: with the denser worlds, the single foliage mesh still fits in u16 indices in six worlds. cargo test 101/101.

## Round 62: prop wash on the ground (#34, #86)

(Replaced by `src/downwash.rs`, see "Rotor wash" at the end.)

- Below 3 m above the ground (or above the water surface) the downwash throws a ring of small grains out from under the quad. They spread along the ground, slow down, settle and fade in under a second. The rate goes up toward the ground and with throttle (`wash_rate`), and it's capped at 360 live grains. Nothing comes off while the quad sits on the pad.
- The tint comes from the world (`wash_color`): its ground colour for dust, sand and gravel, white in snow worlds, and white-blue spray over water.
- Snow worlds (#86): while the wash is strong, a pale scoured disc with a brighter swept arm is left on the snow every 0.25 s. Each mark fades over 2.5 s, and at most 16 are kept.
- Headless hook: `BOSCO_WASH_LOW=1` pins the quad 1.2 m above the ground once the race is live. Checked in WinterMood and the old desert.
- Test: `prop_wash_kicks_up_near_the_ground_only`. cargo test 102/102.

## Round 63: city windows light up at night (#107)

- In City-kind worlds with NIGHT MODE on, every building-sized landmark box (at least 6 m tall and 4 m wide each way) gets lit windows on all four faces. There is one row per 3 m floor and one column per 2.6 m. About a third of the windows are lit: two tungsten shades plus the odd cool TV-blue one. Unlit windows are left out so the facade shows. Sheds, poles and day palettes get nothing.
- The windows are generated quads (no texture), batched into a few meshes (16k-vertex chunks for u16 indices). They're built once per world/seed and drawn after the landmarks, under the fog material.
- Checked headless with Paris at night (`BOSCO_WIDX=16 BOSCO_NIGHT=1`): 810 lit windows.
- Test: `city_windows_light_a_share_of_each_facade`. cargo test 103/103.

## Round 64: neon signs in Paris at night (#113)

- (Gone with the old Paris.) With NIGHT MODE on in Paris, the ten building-sized landmarks closest to the race line each carry a vertical blade sign. Each sign sticks 1.3 m out of the facade that faces the course, a little above half way up, so you see it head-on when flying down the street. A sign has a dark frame, a bright neon panel on each side (pink, cyan, green, yellow, violet) and a soft glow halo. One sign buzzes on and off.
- They're drawn as frustum-culled boxes after the landmarks. Daytime and other worlds are unchanged.
- No rain pass exists yet (#84), so the wet-ground reflection from the issue has nothing to hook into. It can follow once rain lands.
- Test: `neon_signs_hang_on_paris_facades_facing_the_course`. cargo test 104/104. Checked with a Paris night chase shot.

## Round 65: rain in Paris and Fjordland (#84)

(The new Fjordland, Stormfjord, is damp but dry; the arena WindyMeadow kept the rain.)

- Rain falls in Paris and Fjordland, picked through the #35 weather hook (`rain_world`), so per-world selection stays in one place.
- Screen-space streaks: 320 slanted streaks falling at 900–1600 px/s.
- Wet ground: the ground tint is 20 % darker in rainy worlds (`RAIN_WET`).
- Soft rain bed: a synthesised 6 s loop (hiss, low rumble, droplet ticks) whose tail is cross-faded into its head so the seam is silent. It plays only in rainy worlds, fades in and out, and goes quiet in the menu and on pause.
- Tests: the loop is ≥ 4 s, the byte-rate is sample_rate × block_align, and the loop seam is smooth. Wet tint applies only to rainy worlds.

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

## Round 75: spectate your best run (#44)

- S on the results card replays the saved best ghost under a free camera: orbit by default (arrows steer yaw and elevation, C swaps to a chase cam trailing the ghost), ESC or a click bails back to the menu.
- The replay loops: playback time wraps into the ghost's recorded range instead of freezing on the last frame, and the 6 s auto-restart holds while spectating.
- Headless hooks: BOSCO_SPECTATE=frame enters spectate at that frame, BOSCO_SPECTATE=frame:chase starts on the chase cam.
- Test: wrap law, chase trails behind and aims ahead, orbit radius/height/aim, None outside the recording. 135/135 release tests.

## Round 76: course-side furniture (#41)

- Sponsor banner poles and three-tyre stacks stand between every second gate, alternating sides and kinds, just outside the obstacle keep-clear band and seated on the terrain.
- Purely cosmetic: brushing a banner whips its cloth (the whip impulse feeds the banner wind law); brushing a tyre stack topples it one tyre at a time, each tyre starting 0.12 s after the one below and taking 0.5 s, rotating about the stack base toward the impact. No push-out, no damage; nothing spawns in freestyle.
- BOSCO_FURNDBUG logs the placed pieces.
- Test: whip decay + topple stagger law, tyre offsets fall over toward the impact, placement law. 143/143 release tests.

## Round 77: guided training course (#38)

- The HOME tab TRAINING row starts a guided quarry course: hover over the pad ahead, fly through the ring, complete one flip.
- Each step shows a cyan hint line with a step counter and completes on action; K skips; no timer; collisions are forgiving (obstacle hp set to infinity so nothing breaks); a mustard target ring marks the gate step; STEP DONE / TRAINING COMPLETE flash on completion.
- The hover zone+speed+hold law, the gate plane-crossing law and the clamped step advance are pure functions and unit-tested.
- BOSCO_TRAIN reproduces the run headless. 147/147 release tests.

## Round 78: the CONNECT CONTROLLER screen is never a dead end (#229, seed item 3)

- Repro: start with no calibration file and no `BOSCO_NOCAL`, on a machine with no `/dev/input/js*` node. The first-run screen selected GAME CONTROLLER, and ENTER walked into an axis check on a device that doesn't exist.
- Fix:
  - With no device present, SKIP is pre-selected, so ENTER goes straight into the game.
  - ESC on that screen also skips.
  - GAME or RADIO with no device now stays put, moves the cursor to SKIP and shows a hint instead of starting an empty axis check.
  - The screen says "or press ENTER on SKIP / ESC to fly with the keyboard".
- With a controller plugged in, the calibration walk is unchanged.
- Test: the `cal229_tests` choice table (`cal_phase1_pick`).

## Round 78: VTX pass leaves the GL state in peace (#229 seed 1)

- With the analog VTX post pass on, the raw-GL pass used to leave unit 0 bound to a VTX texture with blend disabled, so the first 2D draw after the blit sampled the wrong texture unblended: the HUD rendered as solid white blocks under llvmpipe.
- The pass call site now saves the real unit-0 texture binding and the blend state before the pass and restores both after the blit. Depth test and cull stay as the pass left them on purpose: re-enabling them made the whole 2D HUD vanish, and the residual mismatch is harmless because the next 3D draw re-syncs those caches.
- Proof: BOSCO_VTX=1 BOSCO_VTXP=2 renders the HUD crisp with the pass active; the same shot before the fix showed white-block glyphs.

## Round 79: one prop-wash system per surface (#229, seed item 2)

(Replaced by `src/downwash.rs`, see "Rotor wash" at the end.)

Two prop-wash effects used to fire together over snow by accident: the
radial dust puffs from #34/#86 (which run on every surface) and the snow
spray bursts with their own swirl marks. `wash_kind(snow, over_water)` now
makes the choice explicit: dry snow runs the spray (and its swirl marks),
every other surface, including open water in a snow world, runs the puffs.
The older duplicate swirl marks were removed because the spray system draws
its own. `BOSCO_WASH` still forces the spray anywhere for headless checks.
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
(Dome, picture and test went with the old map; see Stormfjord in
docs/PLACES.md.)

Seed-4 matrix summary (22 worlds x VTX presets 0-4 x day/night, frame 300):
no black or white frames, no NaN geometry, no panics besides the expected
no-ALSA audio thread, and the minimap was present in every shot. The other
odd frames (a bright vertical streak, black bars near the lens) were the
camera brushing a gate post or course-side pole while the demo was slowed
by the VTX pass on llvmpipe, not render faults.

## Round 83: #217 shot pairs completed for the last five worlds

The #217 revamp had before/after pairs in `docs/worlds/`
for maps that were made anew since. QuarryValley, AlpineRide,
WinterMood, Rudersdorf and Fjordland now have the same treatment: the
"before" build is `658f1f4~1` (before the all-worlds dressing upgrade),
the "after" build is current main, and both states of a pair share one
camera pose so the diff is honest.

(The pairs of Rudersdorf and Fjordland went with the old maps.)

WinterMood and Rudersdorf ship top-pose pairs only: the low chase pose
renders at ~5 min/frame under llvmpipe on those two worlds (foliage SSS
and rail geometry), while the top pose completes in seconds.

The landmark-set half of the acceptance criterion is machine-checked by
`landmark_sets217_tests`: the nine #217 worlds must not produce identical
`build_landmarks` geometry lists, pairwise.

## Round 84: BOSCO_FT frame-time probe (#217 acceptance harness)

`BOSCO_FT=1` makes the main loop print the mean per-frame milliseconds over
the last 60 frames (`ft frame N ms X.X`). Added because the #217
pre/post-revamp frame-time acceptance check could not be resolved with
heartbeat frame counts on this box: same-binary variance spanned 1.7x (new)
to 26x (old) under llvmpipe, and one old-binary run never left pre-update so
its sample was menu render, not flight render. The comparable live-state
samples (new 80-81 frames/180 s vs old 81/180 s) agree within 1%, which is
consistent with the 10% claim but too noisy to prove it here. #217 stays open
for the human eyeball pass and a quiet-machine rerun with this probe.

## Round 85: BOSCO_STATS structural frame-cost hook (#217 acceptance harness, round 2)

Wall-clock frame time on this box varies 1.7x-26x between runs of the same
binary (llvmpipe), which swamps the geometry effect of the map fixes, so
#217's acceptance check got a deterministic proxy instead: `BOSCO_STATS=1`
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

## Stick, motors and battery (src/power.rs)

Half stick makes 44 % of full thrust, a 5" draws 108 A at full throttle and its
pack gives in by 2.3 V there, as measured on real ones. Figures and sources:
[docs/DRONES.md](docs/DRONES.md#stick-motors-and-battery).

Autopilots (return to home, the demo pilot) say what motor speed they want and
`power::autopilot_stick` makes a stick of it, whatever the size and the pack.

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

`BOSCO_WASH_LOW=0.3` pins the quad 0.3 m above ground, water or roof (1 means
1.2 m, 1.0 is 1 m), with `BOSCO_AT=x,y,z` over that place.

## Maps that were taken out

Bardwell, 61RA, Disney and Festival are no longer in the game. The other maps
keep their number (`BOSCO_WIDX` takes a number or a name; the old numbers 8, 15,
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

## Where the game began

The project began in December 2026 as a fan-made remake of another game,
TRYP FPV, and at first used files taken from it: sounds, textures, terrain and
placements. All of those files have been replaced by work of our own or open
data since. What each file is and where it comes from, and the few values that
are still the same, is in [docs/ASSETS.md](docs/ASSETS.md).
