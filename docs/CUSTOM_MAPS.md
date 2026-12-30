# Custom maps and games

CREATE > MAP EDITOR makes maps, SOLO > CUSTOM GAMES plays them. The game
comes with two, CONTAINER YARD (a race of three laps) and CASTLE RUIN
(freestyle); EDIT A COPY shows how they are built.

## Your first track in 6 steps

![Course, objects, ground, and the map in flight](pr/editor.jpg)

1. **New map.** CREATE > MAP EDITOR > NEW MAP. Click a landscape (PLAIN is
   the easiest), then START BUILDING.
2. **Gates.** COURSE is open already: click onto the ground five times, in a
   wide circle, in the order they are flown. The gates turn by themselves and
   the start stands in front of gate 1. Right click when done. The panel says
   if something is missing.
3. **Things.** BUILD: click a picture, then where it goes. Right click: done.
4. **Fly.** TEST FLIGHT or F5. Esc leads back to where you were.
5. **Improve.** SELECT: drag what is in the way, R turns it, Del deletes it,
   Ctrl+Z takes anything back. GROUND raises hills, PAINT makes a road.
6. **Finish.** GAME: a name, laps, time of day, wind. EXIT; the map saves
   itself. It is now in SOLO > CUSTOM GAMES, and EXPORT AS A FILE makes a file
   for friends.

| | |
|---|---|
| Right button, arrows | look around |
| Wheel, W A S D, Q E, Shift | closer, move, down and up, faster |
| 1 to 6 | SELECT, BUILD, GROUND, PAINT, COURSE, GAME |
| Drag, R, Page up/down | move, turn, lift what is picked |
| Ctrl+D, Del | copy, delete |
| Ctrl+Z, Ctrl+Y | undo, redo (250 steps) |
| Drag on nothing, Shift+click | pick many |
| G, T, H | snapping, view from above, help |
| [ ] | size of the brush |

The bar at the top shows how full the map is. COURSE says what a course still
lacks: gates in the ground, in a wall, too close to each other, outside.

There is no editor on phones; maps from others can be opened and flown there.

## Where files are

`custom_maps/` beside the options holds the player's maps, `exported_maps/`
what EXPORT AS A FILE wrote (the whole path is shown). A file comes in by OPEN
A .BOSCO FILE or by dropping it on the window while a menu is shown. In the
browser maps lie in its storage, export is a download. COPY SHARE CODE puts a
map as text (`BOSCO1-...`, without its picture) in the clipboard, PASTE A SHARE
CODE reads one. What arrives is shown first and only added after ADD TO MY
MAPS, under a new name if there is one of that name already.

Records and ghosts belong to `Custom/<hash>`: 64 bits over everything that
changes the flight (ground, objects, course, rules), not names, picture, medal
times and time of day. A changed map begins with new records. Nothing of it
goes to the leaderboards of the maps of the game.

## `.bosco`, version 1

Little endian. No text in a file is ever a path, an address or a program.

    "BOSCO", version (u8), sections, CRC-32 of all before it (u32)
    section: tag (u8), length (u32), bytes

| Tag | What | Bytes |
|---|---|---|
| 1 | landscape | size, landscape, roughness, sea, vegetation (u8 each), seed (u32), water yes/no (u8), its level (i16), then name, author, description (u16 length, UTF-8) |
| 2 | rules | mode, laps, kills, bots, level, guns, wind, time of day, explosions (u8), limit in s (u16), aircraft (u32, a bit each, 0 for all), 3 medal times (u16, 0.1 s), count and pairs (u8, i32) for later modes |
| 3 | heights | difference to the generated landscape, (n + 1)² points every 4 m, in 1/16 m |
| 4 | paint | difference to the generated one, (2n + 1)² points every 2 m, 7 materials |
| 5 | objects | count (u16), then kind, place (cm), turn (0.1°), size (dm), style, colour, number |
| 6 | spots | start, gates, spawns, targets, route: count (u8), then x, z (i24, cm), y (u16, cm), yaw (u16, 0.1°), kind (u8) |
| 7 | picture | 128 x 72, 6 bits a colour |

3, 4, 5 and 7 are squeezed by an adaptive binary range coder, all models in
`src/editor/pack.rs`. Sections 1, 2 and 6 always exist, the others only if they
say something. Unknown tags are skipped with a note, unknown kinds of objects
too; a higher version is refused with the advice to update. The landscapes of
`src/editor/generate.rs` are part of the format: a test holds them to what they
are, new ones get new numbers.

### Limits

| | |
|---|---|
| file | 1.5 MB (usual ones have 5 to 20 KB); share code 120,000 letters |
| map | 512 or 1024 m a side, heights -120 to 700 m |
| objects | 2500, of these 1200 plants and rocks |
| triangles of all objects | 800,000 in the editor; files up to 1,000,000 |
| gates | 64, with laps 128 to fly through |
| name, description | 24 and 160 letters |

Everything is checked while it is read: a count is compared with its limit
before anything is reserved for it, every number is forced into the range the
editor offers, the size of heights, paint and picture follows from the header
alone. `FUZZ=1000000 cargo test --release fuzz` reads a million broken files.

800,000 triangles are what a full map may have to draw no slower than the
campus. `cargo test --release full_maps -- --ignored` with `ED_FULL=<folder>`
writes such maps, `BOSCO_MAP=<file> bosco-tech-fpv --benchmark` measures one.

## Adding things

- **An object**: a row in `src/editor/kit.rs` with a new number and its builder
  in `src/places/custom.rs`. A test checks every kind in its least, usual and
  largest size. `BOSCO_MAP=cards:<file.png>` renders the pictures of the
  catalogue (`assets/look/catalogue.jpg`).
- **A mode**: a row in `src/custom.rs`. RACE and FREESTYLE can be picked. The
  rows for DOGFIGHT and KAMIKAZE are there, and so are spawns, targets and a
  route in the file, but nothing offers them yet: bots find their way by data
  worked out for each map of the game.

`BOSCO_MAP=<file.bosco>` flies a map at once, with `BOSCO_EDIT=1` it opens in the
editor; `BOSCO_MAP=create` opens the page of a new map.

## Custom maps online: a proposal, not built

1. A room is opened with the hash of a map. The host sends the file (at most
   256 KB, in pieces) to the server, which keeps it in memory with the room and
   forgets it with the room. Nothing is written to a disk.
2. The server reads the file with the same `pack::read` and its limits, checks
   the hash and derives from it what it needs: gates, pads, targets and heights.
   This needs `editor/{map,pack,generate,kit}.rs` as a crate of their own that
   does not know macroquad.
3. Who joins is told the hash. A client that lacks the map asks for the pieces,
   reads them with the same limits, shows picture and name and asks once before
   loading. One file per room, a limit on bytes per second and address.
4. Race and freestyle first: the server only passes positions on and checks the
   order of the gates. Dogfight and Kamikaze need solid objects and ways for
   bots on the server, worked out from the collision triangles of the map.
5. Names and descriptions of maps are text from strangers: the filter for pilot
   names applies, hosts can be reported, rooms with custom maps are marked and
   can be hidden.
6. It needs a new protocol number; old clients do not see such rooms.
