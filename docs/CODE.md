# For developers

Notes on building, testing and how things work inside. Back to the [README](../README.md).

## Developer notes

Building in a minimal container needs the X11/GL/Xkb libraries at *runtime*
only (they are dlopen-ed, absent from `ldd`), plus a real `libasound.so` at
build time. Verified runtime set on Debian bookworm: `libx11-6 libgl1
libglx-mesa0 libasound2 libxkbcommon0 libxi6 libxcursor1 libxinerama1
libxrandr2 libxss1`; with only the first four you get
`LibraryNotFound(DlOpenError("libxkbcommon.so.0.0.0.0"))`.

Headless verification runs the game in a throwaway debian:bookworm container
with Xvfb on `:99`; the game
writes a png via `BOSCO_SHOT=<path>` + `BOSCO_SHOT_FRAME=<n>`. Headless has no
PCM device — quad-snd panics harmlessly on its own thread.

## Sounds and materials

From the repository root use `python3 -I tools/own_audio.py` and
`python3 -I tools/own_materials.py` (NumPy, Pillow) to regenerate the audio,
signs and materials. The latter uses the CC0 ambientCG sources credited below.
Run `python3 -I tools/test_assets.py` to check inventory coverage.
`python3 -I tools/check_audio.py OUTPUT` writes a local listening page,
RMS and peak levels, spectral plots and loop checks for the new sounds.
The native mixer reads PCM16; the website uses browser decoding of FLAC
or WAV for these clips. Check the mix by ear on both platforms.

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
  ([docs/UI_SIZE.md](UI_SIZE.md))
- `BOSCO_CLASS=<n>` — fly aircraft n (9 to 13 are the wings, 14 to 23 the
  quads that came later; numbers in [docs/DRONES.md](DRONES.md)).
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

## Motors (src/motors.rs)

A quad turns because its four motors pull unevenly, not by itself. The flight
controller compares the turn rate with what the sticks (or the angle mode) ask
for and shifts thrust from one side to the other; the motors need their time to
follow and the body has to be sped up and stopped again. Yaw comes from the
drag of the propellers and is weaker.

![Turn rate against throttle, and the motors in a roll](pr/motors.jpg)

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
[docs/DRONES.md](DRONES.md#stick-motors-and-battery).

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
