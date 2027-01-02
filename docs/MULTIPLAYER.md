# Multiplayer

Dogfight, mini games and bots. To host a server: [SERVER.md](SERVER.md). Back to the [README](../README.md).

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

How they work and how to add a place: [docs/MINIGAMES.md](MINIGAMES.md).

**Kamikaze online.** A round lasts 8 minutes: 3 points for a pilot, 1 for a vehicle or target bot.
Then there are 12 s of results, and the map with the most votes, without craters. A ram
counts for what you had on your screen, on a slow line too, and if two blow up into each other
both get the points. For 3 s after leaving the starting place nobody can be caught. Every
vehicle is at the same place for all players, also when it flees.

**Kamikaze Front.** KAMIKAZE: FRONT in the MULTIPLAYER tab, or SOLO > KAMIKAZE FRONT against bots;
everybody against everybody is KAMIKAZE: CLASSIC. Two invented sides, BLUE (circle) and
ORANGE (triangle), all crews are machines. Destroy the posts, jammers, carriers and trucks of the
others to push the line towards them, within 9 minutes. Each attack costs a drone, trucks bring new
ones. On the ground pick the next one with `1` `2`, the blast button, or the roll stick while the
throttle is down: RADIO is fast, but its picture breaks up far out, behind hills and near jammers;
FIBRE can't be jammed, but is slower, has 600 m and tears when it is pulled around too many corners.
Nets and cages hold a blast, their backs are open. With REDUCED FLASHES on (OPTIONS) the static of a weak link neither flickers nor jumps, and no
warning blinks.
All rules: [FRONT.md](FRONT.md).

![Kamikaze before, and the Front: under a net, next to a jammer, a supply truck, trenches, the end of a round](pr/front.jpg)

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

## The server

How to host one, with all settings: [SERVER.md](SERVER.md).

The server has no flight model, so the game of one of the pilots flies the bots. While
all pilots have games from before the bots, there are none.

In Dogfight and Kamikaze the server knows what is solid on each map and checks shots
and movements, see [Checks](PROTOCOL.md#checks). It can't tell who aims with the
help of a program or sees through walls. Its maps are in `server/src/maps`. After a
change to a world, or for a new one (add it to `MAPS` in `server/src/votes.rs`), make
them again; a test fails if they no longer match, and maps without a file aren't checked:

```sh
cargo test --release make_server_maps -- --ignored
```

The same port speaks plain TCP, WebSocket (`/ws`) and the HTTP calls of older
games, see [docs/PROTOCOL.md](PROTOCOL.md). In the game
`BOSCO_MP_HOST` (or `BOSCO_MP_HOST_RACING`, `_FREESTYLE`, `_KAMIKAZE`,
`_DOGFIGHT`, `_MINIGAMES`) overrides the address and `BOSCO_MP=0..5` joins at start.
`BOSCO_SOLO=3:HARD:ParisSeine` starts a fight against bots, with the name of an arena
(`BOSCO_SOLO=5:HARD:TheCage`) a mini game.
