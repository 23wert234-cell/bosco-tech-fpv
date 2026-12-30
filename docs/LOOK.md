# The modern look

How remade maps are drawn: scanned materials, light worked out from the real
shapes, things built in detail. Gravel Canyon (`QuarryWorks`), Summit Lake
(`AlpineTarn`), Stadium (`ValleyStadium`), Harbor Town (`CoveTown`), Sunken Sands
(`WadiTemple`), Frozen Dam (`FrostDam`), Rust Works (`OldForge`), Silo Valley (`DryKiln`), Ghost Hotel (`RidgeShell`), IronMine (`RedLode`),
Lantern Lake (`KarstTown`), Dust Creek (`PrairieRanch`), Drydock Bay (`DryDock`) and Stormfjord (`Fjordland`) are made this way; what they show and where that comes from is in
[PLACES.md](PLACES.md).

- `src/look.rs`, `src/look/fs.glsl`: drawing. The colour of the ground comes
  from a picture taken from the air, the stones and blades from the scans, laid
  twice in two sizes so that nothing comes back in rows.
- `src/look/kit.rs`: parts to build with (bevelled boxes, steel sections, walls
  with real openings). Every thing says what it touches.
- `src/look/parts.rs`: belts, machines, wagons, small buildings, plants.
- `src/look/shade.rs`: a picture of what the sun sees, made when the map loads,
  and the share of open sky for every corner and every spot of the ground. That
  is worked out beforehand: `LIGHT=/tmp/light cargo test --release bake_quarry --
  --ignored`, then `tools/look_light.py`. Do it again after changing what is
  built or the ground.
- `src/look/check.rs`: `faults` finds things that cut into each other, belts
  through closed walls, faces in one plane, things in the air, sunk into the
  ground or inside out. It works for any map built with the kit; the test
  `built_well` runs it on this one.
- `src/look/house.rs`: masonry with arches, ruins and round towers, houses with
  roofs, windows and balconies, fences, boats.
- Lamps: a part pushes place and strength into `Kit::lamps`; for a style with `lamps`
  `src/look.rs` adds them up in one picture of 512 x 512 spots as seen from above, with
  the height they hang at, so any number of them costs one look-up. It is used at
  night and when the sun is low, never by day. What itself shines is `Rubber` without
  blue in its colour (`LANTERN` in `src/look/fs.glsl`).
- `src/places/scape.rs`: ground, crags, paths, puddles, woods, grass and boulders
  of maps made from survey data; `src/places/alpine.rs`: the first of them.
- Meadows and dry slopes near the camera are drawn blade by blade (`tussock` in
  `src/look/parts.rs`), further off as cards (`herb`). A style with `dry` grows
  straw, low bushes, weeds along walls and stones instead of a meadow (`scrub` in
  `src/places/scape.rs`); its bushes are in the colour of the ground too, so a
  slope looks the same before they are drawn.
- Old plaster (`STUCCO`) has a grain without any direction, spots, places mended
  in another tone and a foot that crumbles; what runs off sills and eaves is in
  `stains` of `src/look/town.rs`.
- `src/look/town.rs`, `src/look/harbor.rs`: streets of a southern town (plaster fronts,
  shops, balconies, tiled roofs, walls against the slope), and what stands at the
  water (boats, pontoons, palms, the wall with its vaults, bridges).
- `src/places/route.rs`: courses. `COURSES=<world> cargo test --release
  make_courses -- --ignored` writes the gates and the times.
- `Style` in `src/look.rs` says which materials and plants a map has; only those are loaded.
- `src/places/quarry.rs`, `src/places/quarry/town.rs`: the works, the houses.
- `tools/look_data.py`, `tools/look_assets.py`, `tools/look_env.py`: make the
  files in `data/places/Quarry_look*` and `assets/look/`. For later maps:
  `tools/look_fetch.py`, `tools/look_land.py` (ground), `tools/look_scans.py`,
  `tools/look_more.py` (materials, firs). Places in France: `tools/look_fetch_fr.py`;
  whole towns: `tools/look_town.py`.

## Quality

| GRAPHICS PRESET | what is different |
| --- | --- |
| LOW | pictures half as large, one shadow sample, no reliefs far off, thinner crowns, plants and small parts end sooner |
| MEDIUM, HIGH | glass, painted steel and puddles mirror the works around (`assets/look/env.jpg`, or the picture of LIGHT.md) |
| ULTRA, EPIC | without LIGHTING, shadows get softer the further what throws them is away |

A browser gets the same shapes with the light between LOW and MEDIUM: no
mirrors, no soft shadows. TREES and VIEW DISTANCE work as on all maps.

## Loading and drawing

The map is made on other threads from the first moment on (`look::early`), the
materials meanwhile on the one that draws; the menu does not wait for either.
Everything of one material lies in few common buffers (`pack`), neighbours next to
each other, a corner in 24 bytes (`small`): a driver minds the changes between
buffers most. Whoever leaves the map frees it (`places::enter`, `places::leave`).

What keeps loading short and small on Linux:

- NVIDIA's driver ties the thread that opens the window to two cores, and all
  threads begun later inherit that. `src/cores.rs` notes at the start what the
  program may use and gives it back to those that make a map.
- The map before is freed as soon as nothing of it is drawn any more, not when
  the next one is finished (`places::forget`); the scans, when the graphics card
  has them.
- glibc has a memory pool per thread, and the threads that make a map live
  shortly: two pools for all of them (`few_pools`).

`BOSCO_LOAD=1` says where time and memory go, one line per phase (`src/phase.rs`).
To measure, don't send the sound to ALSA's `null` device: it never waits, and
the sound thread then takes a whole core.

## Light

On the desktop with LIGHTING on MEDIUM or more it is the one of all maps, see
[LIGHT.md](LIGHT.md): `src/light/look.glsl` and `look_leaf.glsl` end the shaders
here, `look::cast` draws what throws shadows. Of what was worked out beforehand
only the open sky stays, and for leaves the sun, corner by corner; so nothing is
shaded twice. Wear is `lt_wear`, by material (`WEAR` and the last number in
`DRAWN`); streaks and dust of `fs.glsl` step back where it works.

By day Gravel Canyon, Summit Lake, Stadium, Harbor Town and Sunken Sands have deeper shade, clearer air and slightly fuller colours than
others (`sky` in `light.rs`; `noon` of its `Style`, `NOON` in the two endings); none
of it is left at sunset.

Otherwise, in a browser too, the light is that of `fs.glsl`: direction and colour of
the sun, haze and its distances come from `places::Light`; strength of the sun, the
blue of the sky and light thrown back by the ground are worked out of them once a
picture (`lights` in `look::draw`); light inside, film curve and haze towards the
sun stand together at the end of `fs.glsl`. `plants_vs.glsl` has the same numbers
for leaves. The materials for the other light are made when the setting changes.

## Heights (`.hgt`, `PLH2`)

A header in text, then a grey PNG: the difference of each height to what its
neighbours let expect, zigzag coded (0, -1, 1, -2 ...), low and high bytes apart.
`write_hgt` in `tools/look_data.py` writes it, `Relief::decode` reads it.

The place is modelled on a real stone quarry at the foot of a mountain. It is
not meant to be a likeness of the firm that runs it, and shows no names.

## Sources and licences

| Data | Used for | Licence | Credit |
| --- | --- | --- | --- |
| swissALTI3D, swissSURFACE3D, SWISSIMAGE, swisstopo | relief, places and sizes of what stands there, trees, colour of the ground; the same for Alpine Ride and, with houses out of swissBUILDINGS3D 3.0, for Stadium | [open government data, free use with credit](https://www.swisstopo.admin.ch/en/terms-of-use-free-geodata-and-geoservices) | ©swisstopo, data changed |
| LiDAR HD, BD TOPO, BD ORTHO, IGN | relief, houses, retaining walls, streets, rails, trees and colour of the ground of San Carlo | [Licence Ouverte / Etalab 2.0](https://www.etalab.gouv.fr/licence-ouverte-open-licence/) | ©IGN, data changed |
| 3D Elevation Program and NAIP, U.S. Geological Survey / USDA | relief and colour of the ground of Desert Lost Temple, CementFactory, MegaBando, IronMine, Lantern Lake, Dust Creek and Drydock Bay | public domain | Data courtesy of the U.S. Geological Survey; USDA; data changed |
| Copernicus GLO-30 | the mountains around | [Copernicus DEM licence](https://dataspace.copernicus.eu/explore-data/data-collections/copernicus-contributing-missions/collections-description/COP-DEM) | see [PLACES.md](PLACES.md) |

Scans of [Poly Haven](https://polyhaven.com/license), changed:

| Used for | Scans | Licence |
| --- | --- | --- |
| ground | [gravel_stones](https://polyhaven.com/a/gravel_stones), [brown_mud_rocks_01](https://polyhaven.com/a/brown_mud_rocks_01), [leafy_grass](https://polyhaven.com/a/leafy_grass), [rock_face_03](https://polyhaven.com/a/rock_face_03) | CC0 1.0 |
| streets | [Asphalt015](https://ambientcg.com/a/Asphalt015) of [ambientCG](https://docs.ambientcg.com/license/) | CC0 1.0 |
| walls and steel | [concrete_wall_009](https://polyhaven.com/a/concrete_wall_009), [box_profile_metal_sheet](https://polyhaven.com/a/box_profile_metal_sheet), [rusty_metal_04](https://polyhaven.com/a/rusty_metal_04) | CC0 1.0 |
| leaves, grass and weeds | [tree_small_02](https://polyhaven.com/a/tree_small_02), [island_tree_01](https://polyhaven.com/a/island_tree_01), [shrub_04](https://polyhaven.com/a/shrub_04), [shrub_03](https://polyhaven.com/a/shrub_03), [nettle_plant](https://polyhaven.com/a/nettle_plant), [weed_plant_02](https://polyhaven.com/a/weed_plant_02), [grass_medium_01](https://polyhaven.com/a/grass_medium_01), [grass_medium_02](https://polyhaven.com/a/grass_medium_02), [dandelion_01](https://polyhaven.com/a/dandelion_01) | CC0 1.0 |
| masonry, wood, roofs, plaster | [old_stone_wall](https://polyhaven.com/a/old_stone_wall), [wood_planks_grey](https://polyhaven.com/a/wood_planks_grey), [roof_slates_02](https://polyhaven.com/a/roof_slates_02), [clay_roof_tiles_02](https://polyhaven.com/a/clay_roof_tiles_02), [white_plaster_rough_01](https://polyhaven.com/a/white_plaster_rough_01); the grey tiles of ChinaRace are the clay ones (`tools/look_grey.py`) | CC0 1.0 |
| desert: sand, stony ground, courses of stone, mud | [sand_03](https://polyhaven.com/a/sand_03), [gravelly_sand](https://polyhaven.com/a/gravelly_sand), [large_sandstone_blocks_01](https://polyhaven.com/a/large_sandstone_blocks_01), [sandstone_cracks](https://polyhaven.com/a/sandstone_cracks) | CC0 1.0 |
| straw on dry hills (`tools/look_straw.py`) | [withered_grass](https://polyhaven.com/a/withered_grass), by Charlotte Baglioni | CC0 1.0 |
| snow: soft, crusted, piste (`tools/look_snow.py`) | [snow_02](https://polyhaven.com/a/snow_02), [snow_03](https://polyhaven.com/a/snow_03) | CC0 1.0 |
| firs | [fir_tree_01](https://polyhaven.com/a/fir_tree_01) | CC0 1.0 |
| things | [boulder_01](https://polyhaven.com/a/boulder_01), [namaqualand_boulder_03](https://polyhaven.com/a/namaqualand_boulder_03), [barrel_03](https://polyhaven.com/a/barrel_03), [old_tyre](https://polyhaven.com/a/old_tyre), [concrete_road_barrier_02](https://polyhaven.com/a/concrete_road_barrier_02), [concrete_road_barrier](https://polyhaven.com/a/concrete_road_barrier), [utility_box_02](https://polyhaven.com/a/utility_box_02), [small_lpg_tank](https://polyhaven.com/a/small_lpg_tank) | CC0 1.0 |

Buildings, belts, machines, cars and wagons are made in code for this game;
`env.jpg` is a picture the game took of itself.
