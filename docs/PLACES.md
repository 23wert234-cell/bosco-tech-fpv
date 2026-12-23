# Real places

Three maps are real places, rebuilt from open survey data at true scale: one
unit is one metre. They are ordinary worlds with a race course and freestyle,
at the end of the map list. A fourth, the College Campus, is a made-up college
built the same way, and Quarry Valley is made up altogether. Code: `src/places.rs` and `src/places/`; data:
`data/places/`; converter: `tools/places_data.py`.

No photographs, commercial models or map imagery are included. Photos were
only looked at to compare. All surfaces are drawn by a shader from generated
noise, and every building, arch and tomb is made in code.

## How it works

- The ground is a height grid. Where it is steep, or where there is an arch, a
  tunnel or a canyon, squares of 32 m become solid rock, meshed at load time.
- Drones and planes collide with the same triangles that are drawn, so what
  looks open is open. `cargo test places::` flies every gate, opening and pad.
- In Kamikaze the targets stand on open ground, from a fixed list. A blast
  destroys targets, trees, gates, furniture and vehicles. Rock, ground,
  buildings and the viaduct stay whole and only keep a scorch mark.
- The country beyond the map comes from Copernicus heights, to look at only.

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

## College Campus

![College Campus](worlds/college_campus.jpg)

A made-up college; buildings and ground based on open data. The map is for
practice in the simulator, not a survey, and doesn't replace looking at the
real site before a flight.

1.4 x 1.4 km: low houses around a lawn, halls in steps, a football field with a
track, two baseball fields, car parks and the streets around them. It is the
map of SOLO > QUICK RACE until the player picks another. Racing and freestyle
only: votes, menus and servers don't offer it for Kamikaze or Dogfight.

- From data: relief (USGS, 2 m), outlines of houses and streets (OpenStreetMap),
  heights of the roofs, trees, fences, nets, lamps on the grounds, the
  scoreboard and two overhead lines with their poles (USGS laser scan).
- How close, measured against the same scan: roofs of the campus 0.3 m in height,
  fences about 1 m in place. Estimated: outlines of houses and trees 1 m in place,
  poles of the overhead lines 0.5 m. The crowns of the trees are generic.
- Guessed: fronts, windows, colours, cars, hedges, benches, basketball hoops, the
  goals (standard size), lamps along the streets, how far the wires sag, the
  panel of the scoreboard. The names on the houses are only markers.
- Missing: thinner wires below the main ones, wires to single houses, the
  overhead lines further away, fences of the gardens around, anything built or
  planted after the scan. Wires are drawn a little thicker than they are.
- No people, no interiors, no brands.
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

## Quarry Valley

![Quarry Valley](worlds/quarry_valley.jpg)

1.4 x 1.4 km, all made up: ground, buildings and courses are written in
`src/places/quarry.rs` and made while the map loads. It takes the place of an
older map of that name; inside the game and online it is `QuarryTerraces`.

- The way of the stone: dug in the pit (terraces of 14 m, 42 m below the yard,
  with water at its lowest end), up the haul road to the crusher at the edge,
  along a roofed belt to the house of the sieves, from there to three heaps and
  on a second belt to four silos over the siding of the railway.
- Around it: workshop, containers, a portal crane over blocks for masons, the
  ruin of an old sawing hall, office, scales, fuel, a basin for the water of the
  pit, a tunnel to the upper terraces, a village and a river.
- To fly through: workshop, sawing hall, crusher, sieves, both belts, the house
  over the silos and one silo that was cut open, containers, tunnel.
- Five races and 15 challenges in `src/places/quarry_courses.in`. Their targets
  are 1.4 to 1.65 times what a sure pilot needs on paper; `cargo test
  challenge_times -- --ignored --nocapture` prints the table.
- `src/places/props.rs` (vehicles, containers, rails, cranes, belts, sheds) and
  `src/places/ruin.rs` (halls) are meant for other maps too.

## Sources and licences

| Data | Used for | Licence | Credit |
| --- | --- | --- | --- |
| swissALTI3D, swisstopo | relief of Landwasser | [open government data, free use with credit](https://www.swisstopo.admin.ch/en/terms-of-use-free-geodata-and-geoservices) | Source: Federal Office of Topography swisstopo |
| LiDAR HD (terrain and surface models), IGN | relief and trees of Étretat | [Licence Ouverte / Etalab 2.0](https://www.etalab.gouv.fr/licence-ouverte-open-licence/) | IGN – LiDAR HD |
| Copernicus GLO-30 | country around the maps, relief of Petra | [Copernicus DEM licence](https://dataspace.copernicus.eu/explore-data/data-collections/copernicus-contributing-missions/collections-description/COP-DEM) | see below |
| 3D Elevation Program (ground and laser scan), U.S. Geological Survey | relief, heights, trees and poles of the College Campus | public domain | Data courtesy of the U.S. Geological Survey |
| OpenStreetMap | roads, rails, houses, water, woods, paths, sites | [ODbL 1.0](https://www.openstreetmap.org/copyright) | © OpenStreetMap contributors |

The `.json` files in `data/places/` are databases derived from OpenStreetMap
and are available under the ODbL 1.0 as well. The tree list inside
`Etretat.json` comes from LiDAR HD, the one inside `CollegeCampus.json` from the
scan of the U.S. Geological Survey. The lettering of the signs is set in DejaVu Sans.
`tools/places_data.py` makes the data of the first three maps.

Produced using Copernicus WorldDEM-30 © DLR e.V. 2010-2014 and © Airbus Defence
and Space GmbH 2014-2018 provided under COPERNICUS by the European Union and
ESA; all rights reserved. The organisations in charge of the Copernicus
programme by law or by delegation do not incur any liability for any use of the
Copernicus WorldDEM-30.

The heights were cropped, resampled and rounded; the files here are not the
original products.

Dimensions: rhb.ch and Wikipedia (Landwasser Viaduct); lehavre-etretat-tourisme.com,
lieux-insolites.fr and odysseedelaterre.fr (Étretat); archnet.org, visitpetra.jo
and edgepedia (Petra).
