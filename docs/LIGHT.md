# Light of the desktop game

One lighting model for everything out of doors: `src/light.rs` and
`src/light/chunk.glsl`. The website does not have it; there, and with
LIGHTING on OFF or LOW, the shaders run as they stand in their modules and
the picture is the same as before, dot for dot.

## How it works

- `patch` cuts the old ending off a shader and puts the one from
  `src/light/*.glsl` there: `fog` (ground, walls, things), `leaf`, `water`,
  `sky`, `block` (BlockWorld), `place` (the real places) and `glare`. If a
  driver refuses one of them, the old look stays.
- Linear light: a sun, a sky and a ground that throws light back. The haze and
  what windows mirror use the same sky as the one drawn. One exposure and one
  film curve at the end; the middle of the curve is straight, so measured
  colours stay.
- **Shadows** come from one depth texture with four pictures: near, middle and
  whole map from the sun, and one from above for the darkening in corners and
  under things. They hold scenery only and are drawn again when the camera has
  moved a fifth of their width, one per frame, in whole dots, so nothing swims.
- **What flies** is a round shadow worked out in the shader, up to six.
- **Mirrors**: the scenery once around from over the start, 4 x 256 x 256 dots,
  drawn once per map and time of day.
- **Scanned materials** in `assets/scan`: brightness and slope, no colour.
- **Leaves**: twigs of a scan (`leaves.jpg`, made by `tools/leaf_pack.py`) stand
  in for the painted ones, on the same cards. On the hedges of the campus
  `places::hedges` lays more of them; what stops a drone is the smooth shape
  below, as before.
- **Relief and age**: `lt_wear` in `src/light/wear.glsl`, see below.
- **Real places are drawn twice**, depth first without colour, so only what is
  seen gets the light; and their shader is compiled for the one place alone.
- Gates and markers keep the shader they always had.

## Steps

| LIGHTING | shadow texture | scans | graphics memory in all |
|---|---|---|---|
| OFF, LOW | none, the old look | | 189 MiB |
| MEDIUM (default) | 2048 | 512 | 256 MiB |
| HIGH | 4096 | 1024 | 378 MiB |
| ULTRA | 8192 | 1024 | 561 MiB |

Memory is the peak on the campus at 1280x720. There is no extra pass over the
screen on any step.

In the first seconds of flying on every map, and later after 15 slow seconds in
a row, the game may take the setting down a step if it stays under 53 FPS (or
88 % of a lower FPS cap). LIGHTING goes first, the render scale (to 0.75) only
when no light is left. A slow spell in a race, an online game or a recording
waits for its end, because a step can hold up the picture. It says so on the
screen.

What it took it gives back, one step while a map loads, at most once for every
map until the game is closed, and never more than the player had. Before that at
least 90 % of the frames must have needed no more than 40 % of their time, for
20 seconds; how long the card works is known where OpenGL 3.3 tells it, else only
the FPS count. Before a race that has to have been the same map. LOWER IF SLOW in
the video settings turns all of this off, as does any choice there. If the card
says it is out of memory, LIGHTING goes down a step in any case. `Watch` in
`src/light.rs` decides; its tests fly on weak and strong computers made of
numbers.

What MEDIUM leaves to HIGH and ULTRA: scans and `lt_wear` beyond 45 m on walls
and 34 m on the ground, relief of dirt beyond 18 m, soft shadow edges beyond 12 m, the finest octave of the
clouds, wide darkening in corners, two sizes of each scan against repetition.

What HIGH leaves to ULTRA: everything fine beyond `lt_far` metres (80 on the
campus, 100 in Paris and Santa Monica, 60 in Rudersdorf, 160 to 220 where grown
rock is what one looks at: Etretat, Petra, Palos Verdes Cliffs; Gravel Canyon,
Summit Lake, Stadium, Harbor Town and Sunken Sands 80, their rock has its grain from shaders of their own), soft shadow edges beyond 40 m, on leaves beyond 20 m, and five of
the 13 looks at the sky per dot, more from 40 m on. Reads of textures are what
a graphics chip without memory of its own is slowest at.

## Relief and age

`lt_wear(material, alb, N, rough, N0, P, d, how)` changes the linear colour,
the relief and the roughness of a surface: blotches, runs of rain under eaves,
earth at the foot of walls, bare spots and stones in lawns, cracks, mended
places and dust on asphalt. Call it before `lt_shade`; every patched shader has
it. Everything goes by world position, so nothing repeats in step with the
mesh, and fades out before it could shimmer (34 to 45 m on MEDIUM, `lt_far` but at most 130 m on HIGH, 130 m on ULTRA).

| | |
|---|---|
| `material` | `LT_ASPHALT`, `LT_CONCRETE`, `LT_PLASTER`, `LT_BRICK`, `LT_LAWN`, `LT_WILD`, `LT_GRAVEL`, `LT_ROCK`, `LT_SAND`, ... |
| `how` | 1 a place somebody looks after, 2 one nobody does, 0 as new |
| `lt_foot` | set before: height above the foot of the wall in metres; without it the picture from above is asked |
| `lt_edge` | set before: 0 to 1, how close a path or a wall is, for lawns |

It lives on one more layer of the scans, `age.jpg`: own work, made of numbers
by `tools/age_pack.py`. There is no parallax on any step. BlockWorld does not
use it.

## Measuring

`bosco-tech-fpv --benchmark` (or `--benchmark ParisSeine 1280x720`; 1920x1080 if
no size is given) flies the same line once for every step without vsync, about a
minute, and writes the card, its memory if the driver tells, the size, the other
settings that count, average and 1 % low FPS to `benchmark.txt` in the folder it
is started from. It reads the settings but changes none, and no records.
Loading and the first seconds of every step, in which the driver finishes its
shaders, are flown but not counted.

Below each step stands who had how much work in a frame: the card, the game and
the thread that talks to the driver (both Linux only), then the longest frames
with the same numbers and the second they came at. A `?` is what the system does
not tell. Some drivers count the time a card waits as work, so near 100 % for
the card means little if the processor is near it as well.

In the git folder: `git pull && cargo run --release -- --benchmark`.

A laptop may start the game on the slower of its two cards. The benchmark and
the video settings name the one in use. On Linux with NVIDIA's driver this
starts it on the NVIDIA card:

    __NV_PRIME_RENDER_OFFLOAD=1 __GLX_VENDOR_LIBRARY_NAME=nvidia ./bosco-tech-fpv

Milliseconds per frame at 1920x1080 with ANALOG VTX, Tesla V100, 4 processor
cores, 24 December 2026:

| | LOW | MEDIUM | HIGH | ULTRA |
|---|---|---|---|---|
| campus | 2.76 | 3.49 | 4.42 | 5.6 |
| Rudersdorf | 2.93 | 3.69 | | |
| Paris | 3.23 | 3.77 | | |
| Landwasser | 3.17 | 3.71 | | |
| Petra | 2.56 | 2.97 | | |
| OderPowerhouse | 2.90 | 3.75 | | |
| Etretat | 2.36 | 2.80 | | |
| Stormfjord | 2.25 | 2.78 | | |
| Stadium | 2.20 | 2.77 | | |
| Alizol | 2.08 | 2.58 | | |
| Silo Valley | 1.92 | 2.36 | | |

HIGH was made cheaper on 25 December. At 2560x1440 it went from 9.46 to 7.41 ms
in Paris, 8.22 to 7.43 in Landwasser, 7.97 to 7.41 in Rudersdorf; Petra stayed
at 5.3.

(The real places and Stormfjord were measured on a busy machine: give or take
a tenth.) These say how the steps compare, not what another card reaches. In a plain test
that V100 did 1.8 billion multiply-adds and 90 million texture reads per
millisecond in a fragment shader, a quarter of what is written on it.

## For a new place or world

- `BOSCO_SHADER_CHECK=1` has the driver make every shader of every map, step
  and preset, and ends with 1 if it refused one (`src/shaders.rs`). The test of
  the AppImage runs it. Without it a refused shader only means a missing thing.
- `BOSCO_GL_CHECK=1` compares what the drawing library believes of the driver
  with the driver at each draw, slowly. Raw OpenGL belongs into `run_gl`, after
  which the library puts its state back.
- The shared light needs nothing. A new shader needs an ending in
  `src/light/`, a `Kind` and `lit.apply` before it draws.
- Meshes that throw shadows have to be drawn in the loop over `jobs` in
  `main.rs`.
- What a new map needs has to be there before that loop (`Field::ready`, the
  plants): the picture of the whole map is drawn once and stays.
- Gravel Canyon and Summit Lake have shaders of their own ([LOOK.md](LOOK.md)): `Kind::Look`.
- `sky` in `light.rs` closes the eye a little over snow and pale rock
  (BlockWorld, Petra); the light under roofs is set beside `soil`.
- `lt_far` in `place.glsl` says how far HIGH goes.
- `lt_reach` shortens the distances of MEDIUM where much is in view: 0.60 in
  Rudersdorf, so walls there end their wear at 27 m and the ground at 20 m;
  0.42 by the Oder, 0.75 in Petra.
- `GROUNDS` in `light.rs` hands the painted ground of a place to `place.glsl`.
  Ribbons carry their half width (blue, 8 m = 1) and how far in a point lies
  (alpha), for edges that crumble: the ground below shows through. Roads are
  therefore meshes of their own, without a shadow (`is_road` in `places.rs`).
- The worn path of a drawn world says in a normal too short to be one how far
  across a point lies (`course_ribbon` in `main.rs`).
- `look` in `places.rs` says whose branches of the shader a place uses; a new
  place needs an entry or its own, or it gets the ground of Paris.
- `lt_pool` is where rain stands, `lt_soak` how much a surface drinks.
- The shadows are drawn first in a frame and kept: whatever throws one has to be
  the new map's before `lit.frame`. `tools/map_tour.py` flies one game through
  all maps in many orders and looks for crashes, GL errors, leftovers of the map
  before and growing memory; run it after changes to maps or light.
- `soil` in `light.rs` says which scan lies on the ground of a drawn world;
  `place.glsl` chooses them for the real places.

## Sources of the scans

All from polyhaven.com, licence CC0 1.0 (public domain), checked on
polyhaven.com/license on 24 December 2026; packed by `tools/scan_pack.py`.

| file | authors |
|---|---|
| asphalt_04 | Jenelle van Heerden, Sergej Majboroda |
| bark_brown_02, concrete_floor_02, red_brick_03, forrest_ground_01, gravel_ground_01, coast_sand_01 | Rob Tuytel |
| painted_plaster_wall, clay_roof_tiles_02 | Amal Kumar |
| leafy_grass | Charlotte Baglioni |
| rock_face_03 | Dario Barresi, Rico Cilliers |
| weathered_brown_planks | Dimitrios Savva, Rico Cilliers |
| corrugated_iron_02 | Jenelle van Heerden, Sergej Majboroda |

`leaves` is made of [tree_small_02](https://polyhaven.com/a/tree_small_02) and
[island_tree_01](https://polyhaven.com/a/island_tree_01), also from polyhaven.com
under CC0 1.0, by way of the plant sheet of Quarry Valley.
