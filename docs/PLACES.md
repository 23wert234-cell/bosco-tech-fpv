# Real places

Nine maps are real places, rebuilt from open survey data at true scale: one
unit is one metre. Gravel Canyon and Summit Lake stand on real ground too, but
what is built there is made up. They are ordinary worlds with race courses and freestyle.
Santa Monica and three others stand near the end of the map list; Gravel Canyon,
Summit Lake, Rüdersdorf, Paris and OderTwins took the place of old maps
([names](#names)), Palos Verdes Cliffs that of Luminy, and Bosco Tech is the first map of quick
races. Code: `src/places.rs` and `src/places/`; data:
`data/places/`; converter: `tools/places_data.py`.

No photographs, commercial models or map imagery are included. Photos were
only looked at to compare. All surfaces are drawn by a shader from generated
noise, and every building, arch and tomb is made in code.

## How it works

- The ground is a height grid. Where it is steep, or where there is an arch, a
  tunnel or a canyon, squares of 32 m become solid rock, meshed at load time.
- Drones and planes collide with the same triangles that are drawn, so what
  looks open is open. `cargo test places::` flies every gate, opening and pad.
- Collisions, shots and bots look the triangles up in boxes of 4 x 8 x 4 m
  (`Tris` in `src/places.rs`). A scanned thing can put thousands into one box;
  every 16 and every 256 neighbours have the space they take up beside them, so
  most are left out without a look. The tests `leaving_out_changes_no_answer`
  and `no_frame_asks_too_much_of_a_map` (`BT_WORLDS=<world>` for one map) hold
  a new map to that: they count the work, so a slow computer passes too.
- In Kamikaze the targets stand on open ground, from a fixed list. A blast
  destroys targets, trees, gates, furniture and vehicles. Rock, ground,
  buildings and the viaduct stay whole and only keep a scorch mark.
- The country beyond the map comes from coarser heights, to look at only.

## Landwasser Viaduct, Switzerland

![Landwasser](worlds/landwasser.jpg)

1.7 x 1.7 km around the viaduct near Filisur.

- From data: relief (swissALTI3D, sampled at 2 m), track, tunnel, river, roads, houses
  and woods (OpenStreetMap).
- From published figures: six arches of 20 m, five tapering piers, 65 m above
  the river, 136 m long, curve of 100 m radius, 2 % climb, tunnel of 216 m.
- Simplified: the tunnel is slightly wider than the real one (5.5 m) and has
  lamps, there are no overhead wires, houses are plain blocks with roofs, single
  trees are placed at random inside the mapped woods and on steep slopes. The
  train stands still and carries no lettering.
- Course: up the gorge, under the fourth arch and back through the fifth, along
  the deck into the tunnel, out of the cliff and down to the meadow.

## Étretat, France

![Étretat](worlds/etretat.jpg)

2.3 x 2.3 km of the chalk coast in Normandy.

- From data: cliffs, needle, beach and valley (LiDAR HD, sampled at 2 m), 7,000
  trees at their measured place and height, 1,300 houses and the streets
  (OpenStreetMap footprints).
- From published figures and photos: the openings, which a survey from the air
  cannot see. Manneporte about 40 x 50 m, the arch of Aval, the arch of Amont.
- Simplified: calm sea at mean level, no tide; the seabed is flat below 4 m;
  houses have generic fronts; the chapel is a simple model; a strip of meadow at
  the start is levelled for planes.
- Course: off the cliff, through the arch of Aval, around the needle, along the
  beach and through the Manneporte.

## Petra, Jordan

![Petra](worlds/petra.jpg)

2 x 2 km: the Siq, the Treasury, the theatre and the Royal Tombs.

- From data: the path of the Siq, position of tombs and theatre, tracks
  (OpenStreetMap); the mountains (Copernicus, 30 m).
- From published figures: Siq 1.2 km long with walls up to 80 m, Treasury 25 m
  wide and 39 m high with its six columns, gables, round temple and urn. The
  porch and the hall behind it can be flown into.
- Simplified: no open elevation data shows a canyon this narrow, so its walls
  and all rock detail are procedural and the narrowest parts are widened
  from 3 m to about 7 m. Statues are only hinted at; lanterns light the
  path at night. The other tombs are plainer
  versions with estimated sizes, moved some metres to stand in the cliff of
  the coarse heights. The city centre beyond the theatre is left out.
- Course: through the whole Siq, past the Treasury and out towards the theatre.
  It is a course for drones: planes fit, but the bends are very tight for them.

## Rüdersdorf works, Germany

![Rüdersdorf](worlds/rudersdorf.jpg)

1.7 x 1.7 km around the ruin of the chemical works near Berlin, with the
museum kilns, the canal and the edge of the limestone quarry. 36 m above the
sea is height 0; the map is turned by 10.5 degrees so that the halls lie along
its axes.

- From data: the ground (laser survey, 1 m, sampled at 2 m), outline and roof
  height of every hall, the silos, the chimneys (one is broken off at half its
  height) and the shaft kilns, all measured in the laser points because the
  official outlines are up to 5 m off; most trees at their measured place and height;
  bare and green ground from the aerial photograph; roads, rails, water and
  the other houses (OpenStreetMap).
- From photos and descriptions, only looked at: kinds of facade, vaulted roof with its
  cross lights, silos on a table of columns.
- Guessed: everything indoors (floors and their heights, stairs, columns, stumps of the
  rotary kilns), which windows and silos are open, the holes, paint, lamps, the
  opening at the foot of the broken chimney.
- Simplified: woods are filled up between the measured tree tops, other houses are
  plain blocks. The graffiti are scribbles made up by the shader. People, vehicles and
  signs are left out.
- Courses: Kiln Halls goes through the halls, the upper floor of the mill
  and under the silos, for small and nimble craft; Quarry Dive goes round the chimneys and
  down into the quarry, and suits planes.

## Gravel Canyon

![Gravel Canyon](worlds/quarry.jpg)

1 x 1 km of a stone quarry at the foot of a mountain, with the gravel works, the
trading estate beside it and a motorway on pillars; around it 2.5 km of fields and
hills and 29 km of mountains. The ground is that of a real place (quarry at Arvel
near Villeneuve, Switzerland), but the works are made up: it is not meant to be a
likeness of the firm there, and shows no names. 378 m above the sea is height 0.

- From data: relief (swissALTI3D and laser points of swissSURFACE3D, 0.5 to 1 m;
  Copernicus GLO-30 further off), colour of the ground (SWISSIMAGE, shadows and
  what stands there taken out), houses with their roofs (swissBUILDINGS3D),
  trees with their place and height (laser points), line of rails and motorway.
- Made up: belts, screens, halls that can be flown through, wagons, lorries,
  machines, the lorries' tunnel, fronts of the houses, parked cars, lamps.
- The survey sees rock as a smooth slope; ledges and gullies up to 3 m deep are
  added (`crags` in `src/places/quarry.rs`).
- Simplified: leaves let machines through, only trunks are solid, and trees do not
  break in KAMIKAZE. No people, brands or signs.
- Courses: Works Tour (through two halls), Plant Sprint, Hill Climb (up the hill
  and back through the tunnel), Rail And Road (along the rails and under the
  motorway), Valley Loop (wide, suits planes), and 14 challenges. The
  demo pilot flies them all in the test `the_quarry_can_be_flown`.
- It took the place of an older Quarry Valley under the same number.
  Records and ghosts of the two are kept apart.

## Summit Lake

![Summit Lake](worlds/alpine.jpg)

1 x 1 km around a small mountain lake with a rock over its shore, 2.5 km of slopes
and 29 km of mountains around it. The ground is that of a real place in the western
Alps of Switzerland, looked up beforehand for reserves and flying limits; what is
built there is made up, and the game does not say it is that place. 1837 m above
the sea is height 0.

- From data: relief (swissALTI3D, 0.5 m), trees with place and height (the surface
  model of swissSURFACE3D), colour of the ground (SWISSIMAGE, shadows taken out),
  shore of the lake; Copernicus GLO-30 further off.
- Made up: the ruined castle on the rock with gate, keep and hall, the hamlet with
  chalets and barns, the chapel, the jetty with its boats, the broken tower by the
  shore, walls, fences, boulders. No people, brands or signs.
- Added to the ground: ledges in the rock (`crags`), the steps cattle tread into
  steep meadows (`treads`), washed stones along the lake (`src/places/scape.rs`).
- Simplified: leaves let machines through, only trunks are solid; the lake is level.
- Courses: Tarn Circuit (round the lake and through the tower), Ridge And Shore
  (through the castle), Castle Keys (doors and windows of the castle), Meadow
  Sprint (through a barn), High Trail and Far Shore (wide, suit planes), and 14
  challenges. `src/places/route.rs` finds the way between the places a course
  is to pass and sets the gates; the demo pilot flies them all in the test
  `new_maps_can_be_flown`.
- It took the place of an older Alpine Ride under the same number.
  Records and ghosts of the two are kept apart.

## Stadium

![Stadium](worlds/stadium.jpg)

1 x 1 km of a level valley floor between wooded hills, with a small town's sports
ground. The country is that of a real valley in the Swiss midland, looked up
beforehand for reserves and flying limits; the sports ground is made up, and the
game does not say it is that place. 608.5 m above the sea is height 0.

- From data: relief (swissALTI3D, 0.5 m), trees with place and height (the surface
  model of swissSURFACE3D), colour of the ground (SWISSIMAGE, shadows taken out),
  97 houses with their real walls and roofs (swissBUILDINGS3D 3.0,
  `tools/look_houses.py`), the lines of road, lanes and railway; Copernicus GLO-30
  further off.
- Made up: the field with its running track, main stand, terrace, floodlights,
  scoreboard, sports hall, car park and footbridge (`src/look/sport.rs`); windows,
  doors, shutters, chimneys and colours of the houses (`src/look/village.rs`).
  No people, brands or signs.
- Simplified: leaves let machines through, only trunks are solid; the river lies
  dry in its bed behind the trees.
- Courses: Track Lap (round the track), Grandstand Run (both passages of the main
  stand), Gym Circuit (below the scoreboard and through the hall), Floodlight
  Chase (round the masts, high), Valley Mile (wide, suits planes), Road And Rail
  (through the stand and below the footbridge). The demo pilot flies them all in
  the test `new_maps_can_be_flown`.
- The river behind the wood runs where it runs; its water stands level between
  low sills of boulders, which are made up.
- It took the place of an older Stadium under the same name and number. Records
  and ghosts of the two are kept apart.

## Harbor Town

![Harbor Town](worlds/sancarlo.jpg)

1 x 1 km of a small harbour town in a cove, below dry hills of slate; a railway
yard lies above the roofs behind a wall 20 m high. The country, the houses and
the streets are those of a real town at the Mediterranean, looked up beforehand
for reserves and flying limits (over the real one no drone may fly without
leave); the game does not say it is that place. The sea is height 0.

- From data (IGN): relief (LiDAR HD, 0.5 m), 915 parts of houses with outlines from
  BD TOPO and roofs fitted to the laser survey, 170 walls that hold back the
  slope, streets, paths, bridges and rails, trees, colour of the ground
  (BD ORTHO, shadows, cars and boats taken out); `tools/look_fetch_fr.py`,
  `tools/look_town.py`. Copernicus GLO-30 further off.
- Made up: windows, shutters, balconies, shops, chimneys and colours of the
  houses (`src/look/town.rs`), the vaults in the great wall, boats, pontoons,
  palms, light, tables, lamps and cars (`src/look/harbor.rs`). No people, brands
  or signs.
- Simplified: leaves let machines through, only trunks are solid; the sea is level;
  streets run into each other without kerbs.
- Courses: 28, from the beach (Beach Dash, Palm Slalom) and between the boats (Mast
  Alley, Pontoon Loop) to the vaults (Arcade Run, Wall To Wall), the yard
  (Freight Yard, Station Loop), under three bridges in the cutting (Twin Bridges,
  Footbridge Dive), under the coast road (Viaduct Weave, Gully Drop), through
  the streets and over the roofs (Old Town Lanes, Roof Skimmer), up the hills and
  out to sea (Bay Crossing, Last Ferry). The demo pilot flies them all in the test
  `new_maps_can_be_flown`.
- It took the place of an older San Carlo under the same number. Records
  and ghosts of the two are kept apart.

## Sunken Sands

![Sunken Sands](worlds/desert.jpg)

1 x 1 km of dry country below a line of cliffs. Only the ground is real:
badlands in the USA, chosen for the wall of rock behind them and looked up
beforehand for reserves and old sites; the game does not say it is that place.
Temple, village, pyramids and oasis are made up, put together from what such
buildings have in common, and stand for no real ones. No writing, gods or
symbols of a faith are shown.

- From data (USGS, public domain): relief (3DEP, 1 m), colour of the ground (NAIP,
  shadows of the cliffs and bushes taken out, made warmer); `tools/look_fetch_us.py`,
  `tools/look_land.py`. Copernicus GLO-30 further off.
- Made up: all that is built and grows (`src/look/desert.rs`, `src/places/wadi.rs`).
  The ground was levelled under the temple and below the pyramids and dug out for
  the pool.
- Simplified: leaves and cloth of palms and bushes let machines through, only trunks
  are solid; the water is level.
- Courses: 23, through the gate, the hall and the sanctuary of the temple (Pharaohs
  Mile, Sanctum Key, Pillar Walk), along the covered market and through the fort
  (Bazaar Dash, Market Rush), through the great pyramid and the broken aircraft
  (Three Tombs, Tomb Raid, Broken Wing), below the cliffs (Cliff Shadow) and over the
  oasis (Oasis Skim, Date Grove). The demo pilot flies them all in the test
  `new_maps_can_be_flown`.
- It took the place of an older map under the same number. Records and
  ghosts of the two are kept apart.

## Frozen Dam

![Frozen Dam](worlds/winter.jpg)

1 x 1 km of a deep valley in the Alps with a frozen lake behind a dam. Only the
ground is real: a valley in Switzerland, chosen because its lake has been there
for fifty years and the slopes lie open; the game does not say which it is, and
what is built is not what stands there. (Part of that valley is a reserve for
wild animals where real drones may not fly, and part of a landscape under
protection.)

- From data (swisstopo, open government data): relief (swissALTI3D, 0.5 m and 2 m),
  where the wood is (SWISSIMAGE); `tools/look_fetch.py`, `tools/look_land.py`.
  Copernicus GLO-30 further off.
- Made up: the arched dam with its gallery and the ice below its openings, the
  village, the ski jump with its hill, the cable car, the roof against avalanches,
  the hanging bridge, the bus station, the building site, half pipe and kickers
  (`src/look/winter.rs`, `src/places/frost.rs`). All snow: how deep it lies on
  roofs, where the wind keeps the ice bare, what the plough left beside the road.
- Simplified: the ice is level and holds; cabins and buses stand still; branches
  let machines through, only trunks are solid.
- Courses: 22, through the openings of the dam and past its gallery (Crest Line,
  Spillway Split, Arcade Thread, Icefall Climb), under the roof against avalanches
  (Avalanche Alley), through both stations of the cable car (High Wire, Ropeway
  Ride), under the hanging bridge and through the village (Whiteout Mile, Gorge
  Span, Chalet Slalom, Steeple Pass), along the jump, the half pipe and the kickers
  (Table Top, Pipe Dream, Kicker Line), through barns (Timberline Tour, Hayloft
  Hop), the bus depot and the unfinished house (Frostbite Run, Depot Doors, Crane
  Swing). The demo pilot flies them all in the test `new_maps_can_be_flown`.
- It took the place of an older map under the same number. Records and
  ghosts of the two are kept apart.

## Rust Works

![Rust Works](worlds/forges.jpg)

1 x 1 km of a side valley between low, wooded hills, with ironworks that were left
to themselves decades ago. Only the ground is real: a valley in the Haute-Marne in
France, a region that lived from iron for centuries; the game does not say which
it is, and there are no buildings at this spot today. It lies in no reserve and
in no zone closed to drones.

- From data (IGN, Licence Ouverte / Etalab 2.0): relief (LiDAR HD, 0.5 m and 2 m),
  colour of the meadows and where the wood is (BD ORTHO); `tools/look_fetch_fr.py`,
  `tools/look_land.py`. Copernicus GLO-30 further off.
- Made up: the whole works on two terraces with a wall of stone between them: a
  blast furnace with its hoist, dust catcher and three stoves, an older furnace of
  stone, casting hall, rolling mill, sawtooth shed, engine house, ore bins, water
  tower, two chimneys, the gas main, sidings with wagons, a cooling pond, the slag
  heap and three houses without roofs (`src/look/iron.rs`, `src/places/forge.rs`).
  Building types are those usual between 1850 and 1930, not copies of one works.
- What time did: sheets of the roofs are rusty, mossy, bent, slid down or gone;
  soil, slag, gravel and weeds between broken slabs, ruts with puddles, scrap,
  bushes along the walls and young trees in the halls.
- Simplified: water stands only in the pond (puddles are thin), nothing in the
  works moves; branches let machines through, only trunks are solid.
- Courses: 18, lengthwise through both naves of the rolling mill (Rolling Thunder,
  Nave Run), through the vault of the old furnace (Cinder Mile, Terrace Twist, Vault
  Dash), across casting hall and engine house (Blast Round, Straight Through), below
  the ore bins and the hoist (Hoist And Hammer, Slag And Sparks, Under The Bins),
  through the shed (Sawtooth Sprint), around chimney and furnace top (Chimney Screw,
  Crown Of The Furnace), over slag heap and pond (Slag Peak, Pond Skimmer), along
  the gas main and the terraces (Gas Main Weave, Apprentice Lap, Night Watch). The
  demo pilot flies them all in the test `new_maps_can_be_flown`.
- It took the place of an older map under the same number. Records and
  ghosts of the two are kept apart.

## Silo Valley

![Silo Valley](worlds/cement.jpg)

1 x 1 km of a dry valley between golden hills, with a cement works in use and its
quarry. Only the ground is real: a valley in the inner Coast Ranges of California;
the game does not say which it is, and no works ever stood there. No drone ban
and no special airspace lie over it, but part of the country around is public
land with rules of its own.

- From data (USGS, public domain): relief (3DEP, 1 m), colour of the ground and
  where the oaks stand (NAIP, 0.6 m); `tools/look_fetch_us.py`, `tools/look_land.py`.
  Copernicus GLO-30 further off.
- Made up: the whole works along one dry line, as such plants are laid out: crusher
  below the quarry, belt into the stone store, raw mill, silo for meal, preheater
  tower with four cyclones one above the other, a rotary kiln of 62 m on three
  piers, cooler, clinker silo, grinding hall, four cement silos lorries drive
  below, bag filter and stack (`src/look/cement.rs`, `src/places/kiln.rs`). It
  is no copy of one works, and there are no names on it.
- What use did: pale dust on all that lies open, tracks and oil on the slabs,
  streaks on the silos, rust on the kiln, dry weeds along walls, heaps, pallets
  of sacks, drums and barriers.
- Simplified: nothing turns or moves; wires of the power line are not solid.
- Courses: 16, through the grinding hall and below the silos (Clinker Express, Dust
  Devil, Workshop Dash, Under The Silos), lengthwise through the store (Limestone
  Loop, Stone Store), into the quarry (Bench Bowl), between two floors of the
  tower (High Feed, Cyclone Floor), below it (Gap At The Tower), below the cooler
  (Cooler Thread), around the stack (Stack Spiral), along kiln and belts (Kiln
  Shadow, Belt Line, Day Shift, Night Watchman). The demo pilot flies them all in
  the test `new_maps_can_be_flown`.
- It took the place of an older map under the same number. Records and
  ghosts of the two are kept apart.

## Ghost Hotel

![Ghost Hotel](worlds/megabando.jpg)

1 x 1 km of a flat mountain top between wooded ravines, with a large hotel on it
that nobody finished. Only the ground is real: a ridge in the coal country of eastern
Kentucky, levelled by mining long ago and given back to grass and trees; the game does
not say which it is, and no hotel was ever begun there. No drone ban and no special
airspace lie over it. A wildlife area begins about half a kilometre east of the
site, so part of the woods one sees from afar has rules of its own.

- From data (USGS, public domain): relief (3DEP, 1 m), colour of the ground and
  where the trees stand (NAIP, 0.6 m); `tools/look_fetch_us.py`, `tools/look_land.py`.
  Copernicus GLO-30 further off.
- Made up: all that was built (`src/look/shell.rs`, `src/places/ridge.rs`): a tower of
  twelve storeys, one of them without any walls, the lobby before it, two wings of
  which one has come down at its end, a pool hall with an empty pool, a parking
  deck with its ramp, a crane, a water tower, a bridge that ends in the air over the
  ravine, and what the builders left. There are no names on it.
- Measured like the real thing: posts every 5.6 to 8 m, floors 3.6 m apart, stairs
  one could climb, brick set between the posts, bars of steel out of what was never cast.
- What time did: moss and dirt on open floors, rust, puddles, tiles off the walls of
  the pool, brambles along walls, young trees between the buildings.
- Simplified: nothing turns or moves; bars of steel and ropes of the crane are not solid.
- Courses: 16, lengthwise below the tower (Roughcast Rally, Ground Floor Tour), through
  the lobby (Half Built Hustle, Lobby Check In, Service Entrance), along the wings
  (Corridor West), through the pool hall (Deep End), through the storey without walls
  (Top Storey, Sky Lobby), over and below the bridge (Bridge To Nowhere, Under The
  Deck), on two levels of the parking deck (Parking Fine, Level Two Please), around
  crane, water tower and site (Crane Operator, Water Tower Waltz, Inspection Round).
  The demo pilot flies them all in the test `new_maps_can_be_flown`.
- It took the place of an older map under the same number. Records and
  ghosts of the two are kept apart.

## IronMine

![IronMine](worlds/ironmine.jpg)

1 x 1 km above the lake that filled an open iron pit, with the works of a mine that
was given up. Only the ground is real: the edge of a flooded pit on an iron range
in northern Minnesota; the game does not say which it is, and no such works stood
there. It is mineral land of the state, not a park; no drone ban and no special
airspace lie over it.

- From data (USGS, public domain): relief (3DEP, 1 m), colour of the ground and
  where the woods stand (NAIP, 0.6 m); `tools/look_fetch_us.py`, `tools/look_land.py`.
  Copernicus GLO-30 further off. Changed: bare soil is redder than in the picture,
  steep slopes show beds of ore and clay, and rain has cut gullies where water
  gathers on the relief (`tools/look_rust.py`).
- Made up: all that was built (`src/look/mine.rs`, `src/places/lode.rs`): a headframe
  of 41 m with its ropes, the winder house with its drum, a crusher house on
  pillars, a heap of ore over the tunnel it was drawn from, bins over a railway, a
  thickener with its rakes, the changing house, a trestle of timber that runs out
  over the edge, a rope shovel and its lorry. There are no names on it.
- Measured like the real thing: frames of the trestle every 7.6 m, storeys of
  6.4 m, wheels of 4.6 m, a tank 26 m across, tubs and rails to fit each other.
- What time did: rust and red dust on all of it, puddles in the ruts, sleepers and
  rails of wood that are missing, panes that are broken, birches, firs and scrub.
- Simplified: nothing turns or moves; the ropes of the shovel hang still.
- Courses: 16, through the tunnel (Red Dust Run, Ore Road), the winder house
  (Headframe Hustle, Winders Window), the changing house (Change Of Shift), below the
  tower (Under The Wheels) and round it (Up The Tower, Cage Drop), below the bins
  (Bin Runner) and the crusher (Crusher Crawl), and between the frames of the trestle
  (Trestle Tangle, Thread The Timber).
  The demo pilot flies them all in the test `new_maps_can_be_flown`.
- It took the place of an older map under the same name and number. Records and
  ghosts of the two are kept apart.

## Lantern Lake

![Lantern Lake](worlds/chinarace.jpg)

1 x 1 km of a canal town, a lake and rice fields between steep cones of limestone.
**The ground is not in China:** no survey of such country there is open to all, so it
is a valley among the mogotes, the limestone cones of northern Puerto Rico, made by
the same kind of weathering. The game does not say which one; no park and no
special airspace lie over it. No such town stands there or, as it is built here,
anywhere else.

- From data (USGS, public domain): relief (3DEP, 1 m) and colour of the ground (NAIP,
  0.6 m); `tools/look_fetch_us.py`, `tools/look_land.py`. Copernicus GLO-30 further
  off. Changed: the cones are drawn out upwards, 1.85 times as high over the floor of
  the valley (`tools/look_cones.py`), and trees stand where the picture shows woods,
  smaller and sparser on steep rock.
- Made up: town, canal, lake, garden and pagoda (`src/look/lotus.rs`,
  `src/places/karst.rs`), in the manner of old canal towns south of the lower
  Yangtze: white plaster under grey tiles, stepped gables, shop fronts of boards, a
  roofed walk along the quay, three humped bridges, a roofed bridge of timber, a market
  square with its gate and hall, a walled garden with round openings, a pavilion in the
  lake, a pagoda of seven storeys. It is no likeness of a certain town or temple, and
  carries no writing.
- Measured like the real thing: lanes, storeys and bays of the houses, steps, roofs
  that curl up at the corners, boats of 6 to 9 m.
- What time did: damp and moss at the foot of the walls, patches of plaster that came
  off, puddles between the slabs, weeds along the walls, lotus in still water.
- Lanterns of cloth and paper hang along both quays, stand on poles around the lake
  and the causeway and float on the water. They shine from late afternoon until morning
  and light walls, slabs and water around them (`Style::lamps`, docs/LOOK.md).
- Simplified: boats and lanterns hang and lie still; bamboo does not grow out of
  single canes further off.
- Courses: 16, below the bridges (Under The Arches, Three Arches, Over And Under),
  through the roofed bridge (Gallery Gallop), hall and gate of the market (Hall Of Red
  Posts, Close Of Market), the walk along the quay (Arcade Dash, Lantern Lane), the back
  lanes (Back Lane Blues), the garden (Three Moons, Garden Visit, Lake And Moons), the
  pavilion (Pavilion Private), the ground floor of the pagoda (Through The Pagoda, Pagoda
  Spiral) and over the fields (Paddy Patrol).
  The demo pilot flies them all in the test `new_maps_can_be_flown`.
  All are for drones: lanes, bridges and gates are too tight for planes, which have the
  valley, the lake and the hills to fly over in freestyle.
- It took the place of an older map under the same name and number. Records and
  ghosts of the two are kept apart.

## Dust Creek

![Dust Creek](worlds/dustcreek.jpg)

1 x 1 km of dry grassland with a cattle ranch at a creek. **The ranch does not stand
there:** the ground is that of a basin below low bluffs in western Montana, private
land without a building where the game puts them. No park and no special airspace lie
over it. The ranch is no likeness of a certain one and carries no name or brand.

- From data (USGS, public domain): relief (3DEP, 1 m), colour of the ground (NAIP,
  0.6 m), trees where the picture shows thickets; `tools/look_fetch_us.py`,
  `tools/look_land.py`. Copernicus GLO-30 further off.
- Made up (`src/look/ranch.rs`, `src/places/ranch.rs`), in the manner of ranches of the
  northern plains: a red barn with a broken roof, open below and in the loft; a hay
  shed; two silos; an elevator for grain that wagons drive through, bins of steel and
  their lifting leg; pens, a loading ramp and a trailer; a ring for riders with chutes
  and stands; the house with its porch, a wind pump; a truss bridge over the creek and
  a gateway of logs before it; a pond behind a low dam. The creek is cut deeper than it
  is, the yards are levelled.
- Measured like the real thing: boards, beams and stalls, bales of 0.9 m and round ones
  of 1.6 m, rails and wire at the height they have, bridge panels of 4.2 m.
- What time did: ruts, puddles, trodden pens, straw blown out of the shed, weeds along
  walls and fences, scrap in corners, rust on the bridge.
- Simplified: no cattle and no riders; the wind pump stands still.
- Lamps in the barn, the shed, the elevator, on the porch and at the ring light their
  surroundings at night.
- Courses: 16, through the hay shed (Haymaker Mile, Hay Tunnel), the barn (Through The
  Aisle) and its loft (Loft And Found, Silver Silos), the elevator (Grain Run), the
  chutes (Rodeo Roundup, Eight Seconds), the bridge (Creek And Truss, Bridge Toll,
  Pond And Back), along the creek (Down The Draw), over the pens (Corral Crawl), round
  the wind pump, the bins and the house (Wind Pump Waltz, Bin Slalom, Supper Bell).
  The demo pilot flies them all in the test `new_maps_can_be_flown`.
- It took the place of an older map under the same number. Records and ghosts of the two
  are kept apart.

## Drydock Bay

![Drydock Bay](worlds/drydockbay.jpg)

1 x 1 km of wooded shore on a great lake with a small old shipyard. **The yard does not
stand there:** the ground is that of a stretch of low limestone shore on Lake Michigan in
Wisconsin, without a building where the game puts it. The yard, the ship and the tug are
no likeness of certain ones and carry no name, number or brand.

- From data (USGS, public domain): relief (3DEP, 1 m), colour of the ground (NAIP,
  0.6 m), trees where the picture shows wood; `tools/look_fetch_us.py`,
  `tools/look_land.py`. Copernicus GLO-30 further off. The bed of the lake is made up.
- Made up (`src/look/dock.rs`, `src/places/dock.rs`): a filled yard behind walls of sheet
  piles; a drained dry dock with stepped sides, drains and a gate of steel; in it a
  freighter cut in two for a longer middle, and that new piece on blocks on the quay; a
  gantry crane on rails; a shed of steel frames and an old workshop of brick with its
  machines; a slipway with a tug on its cradle; stores, plates, pipes and frames; a
  breakwater of stones with a light at its end.
- Ways through the ship: the gap between its halves, the hold and its open hatch, and a
  cut from side to side framed in yellow. What one sees is what one hits (test
  `ship_openings`).
- What time did: rust in runs below welds and hawse, high-water marks and silt in the
  dock, tar in the joints, oil by the machines, worn safety lines, weeds in seams.
- Lamps on masts, on the crane, in the ship, the shed and the workshop light their
  surroundings at night.
- Simplified: nobody works there; crane and light stand still.
- Courses: 16, through the ship (Split Hull, Keel Haul, Hatch Hopper), the new piece
  (Through The Ring), shed and workshop (Plate Shop Tour, Shed Light, Brick And Iron),
  below the crane (Under The Crane), out to the light (Out To The Light, Beacon Bound),
  along the quay (Leeward Line, Caisson Hop), over the yard (Graveyard Shift, Riveter
  Row, Tugboat Twist, Bow And Stern). The demo pilot flies them all in the test
  `new_maps_can_be_flown`.
- It took the place of an older map under the same number. Records and ghosts of the two
  are kept apart.

## OderTwins: Vogelsang power station, Germany

![OderTwins](worlds/odertwins.jpg)

1.7 x 1.7 km around the ruin of the Vogelsang power station near
Eisenhüttenstadt, with the Oder and its groynes, the dikes, the allotments and
the wooded edge of the valley. **That this is the place the map is named after
is probable, not certain:** two chimneys of 100 m side by side at the Oder fit,
but no source names it. 30 m above the sea is height 0; the map is turned by
7.2 degrees so that the houses lie along its axes.

The power station was built from 1943 to 1945 by Jewish forced labourers and
prisoners of war. It never went into regular service; its machines and steel halls were taken
down as reparations. Around it lay one of the bridgeheads on the Oder in 1945,
where very many died. What is left is a listed monument. The map shows the ruin
only and is no invitation to enter it. It is for racing and freestyle: votes, menus
and servers don't offer it for Kamikaze or Dogfight.

- From data: ground (laser survey, 1 m, sampled at 2 m); outline, floors and
  roofs of the two long houses with the holes in them, the pump house and the
  crusher house, measured in the laser points; height (100 m), place and taper of both
  chimneys; trees west of the river at their place and height; houses and roads.
- From photos and descriptions, only looked at: the open front of the bunker
  house, the bare frame of the pump house.
- Guessed: two of the floors in the eastern part of the bunker house, stairs, columns
  indoors, which windows are open, the openings at the foot of the chimneys (so
  that one can fall through them and leave below), the two huts in the west, lamps,
  rubble, scribbles on the walls.
- East of the river the survey ends some metres behind the bank: from there the
  ground is the coarse satellite model, the dike, the old arm of the river and the trees are
  drawn after the aerial photo, and the height of houses and trees is a guess.
- Simplified: the river stands level at -1.75 m and doesn't flow. The steel
  halls between the houses are gone and are missing here as well.
  There are fewer trees between the houses than in reality, or nobody could fly there.
- Courses: Bunker House goes lengthwise through both houses and between the columns
  of the pump house, for quads; River Run goes low along the Oder, climbs
  and passes between the two chimneys, and suits planes.

## Paris, France

![Paris](worlds/paris.jpg)

1.7 x 1.7 km around the Eiffel Tower: the Champ de Mars, the Seine with four
bridges, the gardens of the Trocadéro, the streets on both banks. The
foot of the tower is height 0, the river lies at -7 m. The map is turned so that the
park runs along its axis; the tower stands at x 0, z -150.

- From data: ground (LiDAR HD, 1 m, sampled at 4 m); 3,300 houses with outline and
  eaves (BD TOPO) and roof height (LiDAR HD); shape of the tower up to the
  second floor (LiDAR HD); quay walls, found as steps in the ground
  model; 7,400 trees, nine in ten from OpenStreetMap, their heights measured; streets,
  paths, lawns, basins, bridges (OpenStreetMap). The next streets as plain blocks and high
  houses up to 6 km away (BD TOPO), hills and river beyond (IGN).
- From published figures: floors of the tower at 57, 115 and 276 m, 330 m to the
  tip, 125 m wide at the foot, arches 74 m wide and 39 m high.
- Guessed: how the ironwork is divided. Legs, crossed girders, arches and
  floors stand where they really are, but there are fewer and thicker bars. The gaps between them
  are open and can be flown through, and so is the hole in the first floor. Also guessed: size of that
  hole, shape of the pavilions, all fronts, shops, roof windows, chimneys, colours, cars,
  boats, lamps, arches and piers of the bridges.
- Simplified: trees along the quays and far from the park are only drawn. Tunnels and
  underpasses are missing. The glass wall around the tower, everything that has to do with its protection
  and all rooms are left out on purpose. The hall that stood on the
  south end of the park until 2024 is not there.
- The river is real water: a machine that touches it splashes and is slowed.
- At night the tower stands in plain warm light made for this map. The real
  lighting and its sparkling show are protected and are not copied.
- No people, names, brands or signs.
- Courses: Tower Dive climbs around the tower and falls through its first
  floor; Seine Bridges runs along the river and under three bridges; Champ De
  Mars is fast and wide and suits planes; Rooftops goes down the
  streets beside the park and back over the zinc roofs.

## Santa Monica, California

![Santa Monica](worlds/santamonica.jpg)

1.7 x 1.7 km of Santa Monica around Santa Monica College, between Pico
Boulevard and Pearl Street: the campus with its halls, sports field, pools and two
parking decks, the low houses and avenues around it, and the freeway in its cut
to the north. x runs along Pico Boulevard to the north-east; the sports field,
45.6 m above the sea, is height 0. The map is not made, checked or endorsed by the college or
the city.

Flying drones there in reality is restricted: the area lies in the controlled
airspace of Santa Monica Airport, and the college asks for written permission
on its grounds.

The map is for racing and freestyle: votes, menus and servers don't offer it
for Kamikaze or Dogfight.

- Measured in the laser survey of 2023: ground (1 m, sampled at 4 m); outline,
  height and roof shape of every building; place, height and width of trees and
  palms (crowns wider than high are drawn a little narrower); the levels, light
  wells and solar roofs of the campus; stand and floodlight masts.
- Measured in the aerial photo of 2024, in colour and infrared: colour of the roofs,
  what the ground is covered with (lawns, beds, light paving, asphalt), place and width of
  the streets, pools, lines of the sports field, waterline and beach. The shadows in
  the photo were worked out from the heights and left out.
- Measured in the survey of 2016: houses and trees outside of the map, down to
  the beach.
- Estimated: all fronts. No picture of them was used, so glass, clay tiles, concrete,
  plaster, windows, entrances, sun shades, stair towers, porches and balconies are drawn to fit
  the height and kind of a building and don't show the real ones. The
  same goes for floors and columns of the parking decks, girders below the stand,
  thickness and piers of the bridges, street lights, parked cars, road lines, the kinds of trees, and what stands on the pier.
- Beside the curved house was a building site in 2024; the walks and beds there are made up.
- Left out: names, lettering, logos, signs, people, house numbers, what is inside
  of buildings.
- The ocean lies 2.5 km to the south-west and 45 m lower. From the ground
  houses and trees hide it; from about 30 m above the field it is a blue strip on
  the horizon, with the beach and the pier before it at their true places. The haze over the water is
  drawn thinner than over the land, so one can see it. The mountains in the north reach 2 to 3 degrees above the horizon. Beyond
  4 km the country is drawn nearer and smaller by the same share, so from the middle
  of the map it looks as high and as wide as it is.
- Courses: Campus Run between the halls, Decks and Pools over the
  upper parking deck and around the stadium, Palm Streets along Pico Boulevard and down into the
  cut of the freeway, under one of its bridges, and Big Loop, a wide round that suits planes.

## Palos Verdes Cliffs, California

![Palos Verdes Cliffs](worlds/palosverdes.jpg)

1.7 x 1.7 km of the coast at Rancho Palos Verdes: a public golf course on the
terraces above the ocean, its clubhouse, ponds and trails, the cliffs and the
beach below, and the streets on the hillside behind. x runs east, z south;
height 0 is the water as the survey has it. The map is not made, checked or endorsed by the
course, its owners or the city.

Flying drones there in reality: the city allows it in only two places in its parks, with a
permit, and on private land only if the owner agrees
([City of Rancho Palos Verdes](https://www.rpvca.gov/1319/Drones)); neither place is on this map.

The map is for racing and freestyle: votes, menus and servers don't offer it
for Kamikaze or Dogfight. It took the place of Luminy, whose data is gone from the
game; saved settings and links with the old name lead here, records are kept apart.

- Measured in the laser survey of 2023: ground (1 m, sampled at 3 m); outline, height and
  roof shape of the houses, taken apart into rectangles; the roofs of the clubhouse, read off by hand to
  about half a metre; place, height and width of trees and palms.
- Measured in the aerial photo of 2024, in colour and infrared: greens, fairways, rough,
  bunkers, ponds, asphalt, bare earth, colour of the roofs. Told apart by a program, so a
  small bunker can be missing. Cart paths and trails, the drive, car parks, terrace and lawns at
  the clubhouse were traced by hand on the same photo.
- Measured in the survey of 2016: houses and trees outside of the map.
- Estimated: all fronts, arcades, windows and doors of the clubhouse, how far its roofs stand
  out, chimneys, the paving, tables, lamps, hedges, palms and flowers around it, which windows are lit at night, the width of the paths
  (2.7 m), the strips of semi-rough and the collars of the greens, cars on the car parks, where on a green the flag stands, the stripes the mowers leave, layers and colours of the
  cliffs, depth of the ponds and the sea floor, the breakers, the kinds of plants.
- Changed: the graded, empty land beside the drive is shown as meadow.
- Left out: names, lettering, logos, big flags, signs, people, golf carts, nets, fences,
  what is inside of buildings.
- Beyond 4 km the country is drawn nearer and smaller by the same share.
- Courses: Fairways from the first tee to the ponds and home, Cliff Dive over
  the edge and along the beach, Hillside up through the streets, and Ocean Sweep, a wide
  round over course and water that suits planes.

## Bosco Tech

![Bosco Tech](worlds/college_campus.jpg)

Modelled on the high school campus of Don Bosco Technical Institute from open data; name and
campus used with permission. The map is for practice in the simulator, not a survey, and doesn't replace looking at the
real site before a flight.

1.4 x 1.4 km: low houses around a lawn, halls in steps, a football field with a
track, two baseball fields, car parks and the streets around them. It is the
map of SOLO > QUICK RACE until the player picks another. Racing and freestyle
only: votes, menus and servers don't offer it for Kamikaze or Dogfight.

- From data: relief (USGS): every metre on the grounds, 512 x 512 m, every 4 m
  around them, every 75 m for the hills on the horizon; outlines of houses and streets (OpenStreetMap),
  heights of the roofs, trees, fences, nets, lamps on the grounds, the
  scoreboard and two overhead lines with their poles (USGS laser scan).
- The ground of the grounds against 1.7 million ground points of the scan: half
  of them within 1 to 2 cm, 95 % within 7 cm, 99 % within 16 cm; turf 3 cm and
  banks 6 cm (95 %). It is drawn in triangles of up to 4 m that follow it to
  2.5 cm, and hit where it is drawn. Lone bumps of the scan are taken out, turf,
  track, courts and car park are smoothed. Under houses it is a guess. Outside
  of the grounds: 95 % within about 15 cm, more at banks.
- How close, measured against the same scan: roofs of the campus 0.3 m in height,
  fences about 1 m in place. Estimated: outlines of houses and trees 1 m in place,
  poles of the overhead lines 0.5 m. The crowns of the trees are generic.
- Grass: short blades on lawns and outfields, longer ones on banks, along fences
  and under trees, a nap on the turf of the field. Where it is dry is made up.
- Fronts after photographs: the big hall, the tower beside the chapel, the
  gymnasium's side towards the courts, the long house at the courts with its
  terrace, the gable ends of the three blocks, the tall house of brick, the open
  way at the front building, the backs of the halls, the courts and the field.
  From photographs without measures, so parts of them can be half a metre off.
- After stills of videos and a photograph all around the lawn: the yard at the fifth
  hall (plaster, windows, hedges, awning), the garden behind the front building (wall
  with the name of the school, pale fields between the windows, shrubs in pots), door
  and windows of the tall house of brick, the gable ends of the three blocks, colours
  and shapes of the trees around the lawn. Their ridges and the heights of the trees
  follow the scan. Estimated: the other two yards, which are made like the first, and
  how far the windows reach down. The wall with the name stands where the photograph
  has a low pale wall of its size. Two trees of the big row stand in the way of the
  race: their crowns can be seen but not hit, their stems are solid.
- The other fronts are guessed, and so are most colours of roofs, cars, benches,
  lamps along the streets, two pylons far off, how far the wires sag and the panel of the scoreboard.
- Only lettering that is there in reality: the big hall's front, the front building,
  the wall in the garden, the white sign, the end zones and the red corner stripes; on which corner the
  stripes are is estimated for some halls.
- Strings of bulbs, wires of the radio mast and nets of the hoops can be seen but
  not hit: nobody can see them in time at speed. Posts, hoops and the mast are solid.
- Missing: thinner wires below the main ones, wires to single houses, the
  overhead lines further away, fences of the gardens around, anything built or
  planted after the scan. Wires are drawn a little thicker than they are.
- No people, no interiors, nothing about how the site is run.
- The corner shop with pumps north-west of the school, around x -250, z -420,
  `src/places/campus/store.rs`. Its name is invented: the real shop's name, logo and
  colours are trademarks and are not in the game, nor are brands on pumps or prices.
  Name and colours of the sign stand in one block at the top of that file.
  From OpenStreetMap and the scan of 2023, within about 0.3 m: place, size and height
  of the shop, its raised walls, the roof over the pumps and the tall sign, the level of the
  lot, the billboard and the roofs of the chapel beside it. (Where the two differ, by up to
  1.3 m, the scan counts.) After the aerial photo, only looked at, within about 1 m: drives,
  bays, beds, hedge, walks and posts. Estimated: all fronts and colours, the entrance
  (on the side of the bays), windows and what is behind them, number and place of the
  pumps and of the posts of their roof, how thick that roof is, lamps and the light of the lot
  at night, ice box, bins, the yard at the back, size of the machines on the roof, the front of the row
  of shops across the side street and the cars. The billboard is empty.
- Course: up the field, over the halls and along the front, down the lane behind
  the low houses, over the lawn, along the drive, behind the long hall, around
  the outfield and home. It stays away from the overhead lines.

Level, open areas for games, `AREAS` in `src/places/campus.rs`, checked by a
test. x points east, z south, in metres; heights are those of the ground in the
middle.

| Area | Middle x, z | Half length, half width | Long side points to | Ground | Slope across it |
| --- | --- | --- | --- | --- | --- |
| Turf of the field | -41.0, -83.7 | 54, 26 | 0.462, -0.887 | 9.2 | 0.2 m |
| Car park, north | 6.0, -199.5 | 28, 12 | 0.888, 0.459 | 11.3 | 1.6 m |
| Dirt infield | -36.0, 97.0 | 17, 17 | 0.255, 0.967 | 6.1 | 0.3 m |
| Outfield | -32.0, 134.0 | 32, 24 | 0.887, 0.462 | 5.7 | 1.0 m |
| Lawn | 113.0, -46.0 | 30, 14 | 0.462, -0.887 | 8.6 | 1.2 m |

Up to 8 m above them nothing is in the way. The goals stand just outside of the
turf's lines, 54.9 m from the middle.

## Stormfjord

![Stormfjord](worlds/stormfjord.jpg)

1 x 1 km of a deep fjord with a fishing village on piles. **The village does not stand
there:** the ground is that of a stretch of coast in the north of Norway, where nothing
is built that the game shows. The game does not say which one.

- From data (Kartverket, 1 m, CC BY 4.0): relief, shore and every tree
  (`tools/look_fjord.py`). Copernicus GLO-30 further off.
- Made up: the island, the skerries and the bed of the sea; it is nowhere deeper than
  4.3 m, as the game knows no more than 4.5 m of water and what sinks deeper would fly
  on below it. No picture from the air is open to all, so the colours are worked out
  from the shape of the land: rock where it is steep, dark where water runs, lichen,
  heath and grass where something can grow, a black line and weed at the shore.
- Made up, too (`src/look/fjord.rs`, `src/places/fjord.rs`): cabins on piles, quays and
  jetties, an open fish hall, sheds for boats, racks with fish, a church of tarred
  wood, a square white light, a hanging bridge, an arch of rock, boats and pens. They
  are no likeness of a certain place and carry no writing.
- Water falls where the land is steepest above the sea: four high falls and a brook.
  They hang a metre clear of the wall, as it is drawn coarser from afar.
- Weather: low clouds on the walls (`src/light/mist.glsl`), spray below the falls, a
  grey sky and white horses out in the open. No rain, and none of it stands
  where one races: the clouds begin 90 m away.
- Lamps on the quays, in the hall, on the ropes of the bridge and in the arch burn from
  late afternoon until morning.
- Simplified: boats, nets and fish hang and lie still.
- Courses: 16, through the arch (Through The Arch, Harbour Lap), the hall (Hall Of
  Nets, Church Bells), below the bridge (Under The Ropes, Stormfjord), around the light
  (Keepers Round), the racks (Stockfish Row), the pens (Pen Patrol), the skerries
  (Skerry Slalom) and the sheds (Boathouse Bay), down the brook (Down The Brook), along
  the shelf (Shelf Road), behind the cabins (Painted Row) and out to the falls (Wall Of
  Water, Headland Falls). The demo pilot flies them all in the test
  `new_maps_can_be_flown`.
- It took the place of an older map under the same name and number, which had no
  courses. The mini game Ribbon Cutting was played on the old land and still is.

## Old maps that are real places

Being rebuilt one after the other from open data. The old maps' own data is not
used; the names of the places come from public news of the game they were in.

| Map | Place | Evidence | Open data | Confidence |
| --- | --- | --- | --- | --- |
| Rudersdorf (done) | former chemical works at Rüdersdorf near Berlin, 52.484 N 13.790 E | named in the news, photos | LGB Brandenburg: 1 m ground, surface model, laser points, LoD2, aerial photo (dl-de/by-2-0) | certain |
| Paris (done) | Eiffel Tower and Champ de Mars, 48.858 N 2.295 E | named in the news; old courses "eiffelDive" and "roadToEiffel" | IGN LiDAR HD, BD TOPO | certain |
| OderTwins (done) | Vogelsang power station near Eisenhüttenstadt, 52.168 N 14.701 E | two 100 m chimneys by the Oder; no source uses the name | LGB Brandenburg: as above | probable |
| Luminy (replaced by Palos Verdes Cliffs) | Luminy in Marseille | named in the news | IGN LiDAR HD, BD TOPO | certain |
| SanCarlo | announced as an invented town on a Mediterranean island | no evidence for one real place | - | none |

## Names

Twelve maps were renamed. Files, records, the server and `data/` keep their keys, the
credits below their earlier names; typed in, every name of a map finds it.

| Shown | Earlier name | Key |
| --- | --- | --- |
| Gravel Canyon | Quarry Valley | `QuarryWorks` |
| Summit Lake | Alpine Ride | `AlpineTarn` |
| Harbor Town | San Carlo | `CoveTown` |
| Sunken Sands | Desert Lost Temple | `WadiTemple` |
| Frozen Dam | Winter Mood | `FrostDam` |
| Rust Works | Forges | `OldForge` |
| Silo Valley | CementFactory | `DryKiln` |
| Ghost Hotel | MegaBando | `RidgeShell` |
| Lantern Lake | ChinaRace | `KarstTown` |
| Stormfjord | Fjordland | `Fjordland` |
| Dust Creek | SpecialBeef | `PrairieRanch` |
| Drydock Bay | Alizol | `DryDock` |

## Sources and licences

| Data | Used for | Licence | Credit |
| --- | --- | --- | --- |
| swissALTI3D, swisstopo | relief of Landwasser | [open government data, free use with credit](https://www.swisstopo.admin.ch/en/terms-of-use-free-geodata-and-geoservices) | Source: Federal Office of Topography swisstopo |
| swissALTI3D, swissSURFACE3D, SWISSIMAGE, swissBUILDINGS3D, swisstopo | relief, trees, colour of the ground, houses, rails and motorway of Quarry Valley; relief, trees and colour of the ground of Alpine Ride; relief, trees, colour of the ground and houses of Stadium; relief and woods of Winter Mood | [open government data, free use with credit](https://www.swisstopo.admin.ch/en/terms-of-use-free-geodata-and-geoservices) | ©swisstopo |
| LiDAR HD (terrain and surface models), IGN | relief and trees of Étretat; relief, tower, roofs and trees of Paris; relief, roofs and trees of San Carlo; relief of Forges | [Licence Ouverte / Etalab 2.0](https://www.etalab.gouv.fr/licence-ouverte-open-licence/) | IGN – LiDAR HD |
| National height model (terrain and surface, 1 m), Kartverket (Norway) | relief, shore and trees of Stormfjord; the colours of its ground are worked out from the shape of the land | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | © Kartverket |
| BD TOPO, IGN | houses and waters of Paris; houses, streets, bridges and rails of San Carlo | Licence Ouverte / Etalab 2.0 | IGN – BD TOPO |
| BD ORTHO, IGN | colour of the ground of San Carlo and Forges | Licence Ouverte / Etalab 2.0 | IGN – BD ORTHO |
| DGM1, bDOM, laser points, LoD2 and DOP20, Landesvermessung und Geobasisinformation Brandenburg | relief, buildings, trees and ground cover of Rüdersdorf and OderTwins | [Data licence Germany – attribution – version 2.0](https://www.govdata.de/dl-de/by-2-0) | © GeoBasis-DE / LGB, dl-de/by-2-0, data changed |
| Copernicus GLO-30 | country around the maps (but not Paris, Santa Monica and Palos Verdes Cliffs), relief of Petra, mountains of Quarry Valley, Alpine Ride, Stadium, San Carlo, Desert Lost Temple, Winter Mood, Forges, CementFactory, MegaBando, IronMine, Lantern Lake, Dust Creek and Drydock Bay | [Copernicus DEM licence](https://dataspace.copernicus.eu/explore-data/data-collections/copernicus-contributing-missions/collections-description/COP-DEM) | see below |
| 3D Elevation Program (ground and laser scan), U.S. Geological Survey | relief, heights, trees, poles and the corner shop of Bosco Tech; relief, buildings and trees of Santa Monica and Palos Verdes Cliffs; relief of Desert Lost Temple, CementFactory, MegaBando, IronMine, Lantern Lake, Dust Creek and Drydock Bay | public domain | Data courtesy of the U.S. Geological Survey |
| NAIP aerial photo, U.S. Geological Survey / USDA | only looked at: ground cover, lines and colours of Bosco Tech; measured: ground cover, streets and colours of Santa Monica and Palos Verdes Cliffs; colour of the ground of Desert Lost Temple, CementFactory, MegaBando, IronMine, Lantern Lake, Dust Creek and Drydock Bay, trees of the latter six | public domain | Data courtesy of the U.S. Geological Survey; USDA |
| TIGER/Line, U.S. Census Bureau | course of the streets of Santa Monica and Palos Verdes Cliffs | public domain | U.S. Census Bureau, TIGER/Line |
| OpenStreetMap | roads, rails, houses, water, woods, paths, sites | [ODbL 1.0](https://www.openstreetmap.org/copyright) | © OpenStreetMap contributors |

The `.json` files in `data/places/` are databases derived from OpenStreetMap
and are available under the ODbL 1.0 as well, except `Fjordland.json` (trees only, from the data of Kartverket, CC BY 4.0) and `SantaMonica.json` and `PalosVerdes.json`, which have
nothing from OpenStreetMap in them: the latter two and the other files of these two maps were made from public domain
data only. The tree list inside
`Etretat.json` comes from LiDAR HD, those in `RudersdorfWorks.json` and
`OderPowerhouse.json` and most houses in the latter from the data of the LGB,
tree heights and houses in `ParisSeine.json` from the IGN, the
tree list inside `CollegeCampus.json` from the
scan of the U.S. Geological Survey. The lettering of the signs is set in DejaVu Sans
and DejaVu Serif. `tools/places_data.py` makes the data of the older places,
`tools/santa_monica_data.py` and `tools/palos_verdes_data.py` that of the two in California.

`CollegeCampus_emblem.png`, on the front of the big hall: school emblem used with
permission; not covered by the project's licence.

Produced using Copernicus WorldDEM-30 © DLR e.V. 2010-2014 and © Airbus Defence
and Space GmbH 2014-2018 provided under COPERNICUS by the European Union and
ESA; all rights reserved. The organisations in charge of the Copernicus
programme by law or by delegation do not incur any liability for any use of the
Copernicus WorldDEM-30.

The heights were cropped, resampled and rounded; the files here are not the
original products.

Dimensions: rhb.ch and Wikipedia (Landwasser Viaduct); lehavre-etretat-tourisme.com,
lieux-insolites.fr and odysseedelaterre.fr (Étretat); archnet.org, visitpetra.jo
and edgepedia (Petra); Wikipedia and kunsttexte.de 2/2002 (Vogelsang); toureiffel.paris (Eiffel Tower).
