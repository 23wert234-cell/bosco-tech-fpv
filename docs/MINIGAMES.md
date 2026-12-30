# Mini games

One room (mode 4) with one game at a time and no end: it goes on until the pilots vote for
another. The rules are the server's, `server/src/room/mini/`; the game has the same files
in it for SOLO, and draws, plays sounds and flies the bots in `src/minigames/` and
`src/bots/mini.rs`.

## What the server decides

| | |
|---|---|
| Vote | more than half of the people, bots don't vote; a lone pilot decides at once |
| Ribbons | 24 m, can be cut from 4 m on; grows again 3 s after a cut with 6 m/s; safe for 3 s after take-off. A CUT counts if cutter and ribbon were there at the times it names |
| Ball | steps of 10 ms, the same code in the game, so both agree between two touches. A TOUCH up to 400 ms late is put where it belongs and the ball flown again from there. Goal 3 points, pass 1, then 3.5 s of pause. After 25 s without a touch it is back in the middle |
| Teams | new pilots go where there are fewer; bots change sides first |
| Goats | 14 and 3 more per pilot, 36 at most; back in the middle 5 s after they came home |
| Filming | up to 10 points/s for near, in the middle and steady, times the action (slide 1.5, jump 2.5, trick 4), times 1 to 3 for a take of up to 20 s. A take ends after 1.5 s without a vehicle |
| Bots | up to `MP_MINI_BOTS` pilots together, flown by the game of one of them |

Without people in it the room stands still. Kinds of aircraft: all, but only multirotors in
DRONE BALL. After a crash one is back at once, whatever AFTER A CRASH says.

## To add a place

One more entry in `ARENAS` in `server/src/room/mini/arena.rs`. Several places of a game take
turns. Rules use the arena's own coordinates: middle at the origin, ground at 0, -Z ahead.

- `on_map: true` with `at`, `heading`, `dress: false`: on a map as it is, like `CampusTurf`.
  The ground has to be level to about 0.2 m where a ball rolls or cars drive, and
  free; `AREAS` in `src/places/campus.rs` has five such places.
- `on_map: false`: level land of its own with sky, soil and plants of `map`; what stands
  on it is built in `src/minigames/arena.rs` for each kind of `field`.
  `map` can also be a land that is no map, like `BOWL`, so it stays when a map goes.
- Clients draw what they have in this table, so a new place needs an update of game and
  server. An older game doesn't know its name, so update both together.
- Then `cargo test --release minigames` (free starts, nets, whole games with bots) and a
  picture: `tools/render_maps.sh NAME`.

`MG_ARENA=TheCage MG_SECS=300 cargo test --release bots_play -- --nocapture` lets six bots of
each level play and prints the scores.

## Surfaces

`src/minigames/arena.glsl` is put into the shaders of the world (`arena::shaders`) and is
loaded only while in an arena, so other maps draw as ever. It has two parts:

- `//ROCK`: the walls of rock around an arena and its ground, for those with land of their
  own (beds, gullies, cracks; bare soil between the grass).
- `//THINGS`: what stands in it. `normal.w` holds the kind (turf, chalk, tarmac, track,
  boards, wood, steel, concrete, kerb, straw, earth: `MATS` and `Mat` in `arena.rs`) and the
  roughness; the alpha of a corner says how new the surface is there, 1 new to 0 worn. So
  `trampled()` wears the grass at the goals, and tight corners get more rubber.

That much needs nothing but noise and is there on LOW and in the browser too. The desktop
light adds the scans of [LOOK.md](LOOK.md) and the ageing of [LIGHT.md](LIGHT.md)
(`#ifdef ARENA` in `src/light/fog.glsl`). Trodden earth (`trail`, `spot`) is a mesh of its
own over the ground whose alpha is how much earth there is; no grass grows on it.

`BOSCO_GLSL=<folder>` with a copy of `arena.glsl` tries changes without a build.
Models, sounds and names were made for this game.

## Texts in the picture

Rules, scores, pointers and names keep off the flight display: `Room` in
`src/minigames/mod.rs` gets the places it takes and looks for a free one, down to 1120 x 630,
which is what a phone of 667 x 375 points has.
