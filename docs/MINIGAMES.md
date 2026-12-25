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
- Clients draw what they have in this table, so a new place needs an update of game and
  server. An older game doesn't know its name: raise nothing, but update both.
- Then `cargo test --release minigames` (free starts, nets, whole games with bots) and a
  picture: `tools/render_maps.sh NAME`.

`MG_ARENA=TheCage MG_SECS=300 cargo test --release bots_play -- --nocapture` lets six bots of
each level play and prints the scores.

Surfaces are the scans of [LOOK.md](LOOK.md) in half size: only their grain is used, the
colour is that of the thing (`MATS`). Models, sounds and names were made for this game.
