# Real places

Four maps are real places, rebuilt from open survey data at true scale: one
unit is one metre. They are ordinary worlds with race courses and freestyle.
Three stand at the end of the map list, Rüdersdorf took the place of the old map
of that name. Code: `src/places.rs` and `src/places/`; data:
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

## Old maps that are real places

Being rebuilt one after the other from open data. The old maps' own data is not
used; the names of the places come from public news of the game they were in.

| Map | Place | Evidence | Open data | Confidence |
| --- | --- | --- | --- | --- |
| Rudersdorf (done) | former chemical works at Rüdersdorf near Berlin, 52.484 N 13.790 E | named in the news, photos | LGB Brandenburg: 1 m ground, surface model, laser points, LoD2, aerial photo (dl-de/by-2-0) | certain |
| Paris | Eiffel Tower and Champ de Mars | named in the news | IGN LiDAR HD, BD TOPO | certain |
| OderTwins | Vogelsang power station near Eisenhüttenstadt, 52.168 N 14.701 E | two 100 m chimneys by the Oder; no source uses the name | LGB Brandenburg | probable |
| Luminy | Luminy in Marseille; the new map shows the Calanques beside it | named in the news | IGN LiDAR HD, BD TOPO | certain |
| SanCarlo | announced as an invented town on a Mediterranean island | no evidence for one real place | - | none |

## Sources and licences

| Data | Used for | Licence | Credit |
| --- | --- | --- | --- |
| swissALTI3D, swisstopo | relief of Landwasser | [open government data, free use with credit](https://www.swisstopo.admin.ch/en/terms-of-use-free-geodata-and-geoservices) | Source: Federal Office of Topography swisstopo |
| LiDAR HD (terrain and surface models), IGN | relief and trees of Étretat | [Licence Ouverte / Etalab 2.0](https://www.etalab.gouv.fr/licence-ouverte-open-licence/) | IGN – LiDAR HD |
| DGM1, bDOM, laser points and DOP20, Landesvermessung und Geobasisinformation Brandenburg | relief, buildings, trees and ground cover of Rüdersdorf | [Data licence Germany – attribution – version 2.0](https://www.govdata.de/dl-de/by-2-0) | © GeoBasis-DE / LGB, dl-de/by-2-0, data changed |
| Copernicus GLO-30 | country around the maps, relief of Petra | [Copernicus DEM licence](https://dataspace.copernicus.eu/explore-data/data-collections/copernicus-contributing-missions/collections-description/COP-DEM) | see below |
| OpenStreetMap | roads, rails, houses, water, woods, paths, sites | [ODbL 1.0](https://www.openstreetmap.org/copyright) | © OpenStreetMap contributors |

The `.json` files in `data/places/` are databases derived from OpenStreetMap
and are available under the ODbL 1.0 as well. The tree list inside
`Etretat.json` comes from LiDAR HD, the one in `RudersdorfWorks.json` from the
data of the LGB.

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
