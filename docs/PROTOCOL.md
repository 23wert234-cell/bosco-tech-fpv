# Multiplayer protocol, version 2

The code is `server/src/proto.rs`; the game includes the same file, so the two
cannot drift apart.

## Transport

One port speaks both, told apart by the first bytes of a connection:

| | how | one message is |
|---|---|---|
| Native TCP | the client first sends the 4 bytes `BTN2` | `u16` length + that many bytes, both directions |
| WebSocket | `GET /ws` with `Upgrade: websocket` (RFC 6455, version 13) | exactly one **binary** WebSocket message |

`ws(s)://host/ws`. The server speaks plain `ws`; `wss` needs a reverse proxy.
A query string is ignored (the game adds `?mode=RACING` so that a proxy can
route by mode). No subprotocol, no extensions. Text messages are an error.
Messages to the server are at most 256 bytes, to a client at most 8192.

Other requests on the port: `GET /health` (text), files from `MP_WEB_DIR` if
that is set, and the calls of the older game (below).

## Encoding

Little endian. The first byte is the message type.

- `text`: `u8` length in bytes + UTF-8
- `vec3`: 3 × `f32`, metres, each below 50 000 (X right, Y up, -Z ahead)
- `craft`: 11 × `u8`: class (index in `DRONE_SPECS`), then `frame_style
  frame_col accent_col prop_style prop_col led_col cam_mount motor_kv
  batt_spec`, then the camera tilt index. Clamp to the known range when drawing.
  Classes 14 to 23 (quads that came later) never go over the line as such, because
  older games and servers take every class from 9 on for a plane. They travel
  as the nearest older quad, 1 3 5 5 7 8 4 4 5 5 in this order, and `led_col` carries
  `(class - 13) << 4` on top of its value. An older game reads that as LEDs off
  and shows the older quad, an older server judges it as that quad; `craft_in`
  and `craft_out` in `server/src/envelope.rs` do both ways. The server passes
  the bytes on unchanged. Of a value that does not belong together only the older quad counts.
- `arms`: 2 × `u8`: gun (table under Dogfight, unknown ones count as 0), colour
  of its tracers (0 = the usual one; only a matter of looks). Always the last
  field of a message, and missing in games and servers from before the guns
- `look`: 2 × `u8`, how a blast is drawn, nothing else: type (0 classic,
  1 mushroom cloud, 2 fireball, 3 shockwave, 4 cluster, 5 fireworks, 6 plasma,
  7 confetti, 8 blocky; unknown ones count as 0) and size (0 small, 1 normal,
  2 large, 3 huge; unknown ones count as 1). Send the type that was drawn, also
  if it was picked at random. Always the last field, passed on unchanged by the
  server; missing in older games and servers = 0, 1
- `state` (38 bytes): `u32` time, `u8` map epoch, `u8` flags, `u8` jump,
  `u8` gates passed, `vec3` position, 4 × `i16` quaternion x y z w (÷ 32767),
  3 × `i16` velocity (cm/s), `u8` propeller speed (÷ 255), 3 × `i8` roll, pitch
  and yaw stick (÷ 127)

Flags: 1 armed, 2 crashed, 4 finished, 8 on the pad, 16 props damaged, 32 safe
from blasts, 64 in the menu. `jump` changes with every teleport (respawn,
restart); never blend between two states with a different `jump`.

All times are the **server clock**: `u32` milliseconds that wrap, so compare
with a wrapping subtraction. Clients estimate it with `PING`: `now + rtt / 2`
of the answer with the smallest round trip among the last few.

A receiver ignores message types it does not know and bytes after the known fields.

## Client to server

| type | name | fields | |
|---|---|---|---|
| 0x00 | NOP | | keeps the connection open |
| 0x01 | HELLO | `u16` version, `u8` mode, `u64` key, `text` name, `craft`, `u8` abilities (may be missing = 0), `arms` wanted (may be missing = 0, 0) | must be first, within 10 s. Abilities, added up: 1 can fly bots, 2 draws vehicles where FLIGHTS says |
| 0x02 | STATE | `state` | up to 30 per second, 2 per second is enough while nothing moves |
| 0x03 | PROFILE | `text` name, `craft`, `arms` wanted (may be missing = 0, 0) | after a change |
| 0x04 | VOTE | `u8` choice 0..2 | |
| 0x05 | GATE | `u8` round, `u8` passed, `u8` gates of the course, `u32` time of the crossing, `u32` penalty ms | passed = gates of the course: finished |
| 0x06 | BLAST | `vec3`, `u16` targets destroyed (bit mask, 0 to 14), `u32` all targets destroyed, `look` | Kamikaze. Older games end after the `u16` or the `u32` |
| 0x07 | CHAT | `text`, up to 80 characters | |
| 0x08 | PING | `u32` any number, `u16` last round trip in ms (0 = not known) | about once a second |
| 0x09 | FIRE | `u32` time, `vec3` from, `vec3` to, `u16` victim (0 = nobody), `u32` time of the victim's pose on the screen, `u8` pellets that hit (may be missing = 1) | Dogfight, one per shot |
| 0x0a | BOT | `u16` id of the bot, then a whole STATE, FIRE, TOUCH or CUT message | only from the player who flies the bots |
| 0x0b | TOUCH | `u8` number, `u32` time, `vec3` own position, `vec3` own velocity, `vec3` ball as it was seen | Mini games, DRONE BALL: ran into the ball |
| 0x0c | CUT | `u32` time, `u16` whose ribbon, `u32` time of its pilot's pose on the screen, `vec3` where | Mini games, RIBBON CUTTING |
| 0x0d | LAUNCH | `u8` drone: 0 radio, 1 fibre, 2 scout, 3 interceptor | Front: waits at a starting place of the own side and wants this one |

Mode: 0 racing, 1 freestyle, 2 kamikaze, 3 dogfight, 4 mini games, 5 front,
255 the server's default (never 3, 4 or 5, whose rules a client must know). A server that doesn't know a mode uses
its default: check the mode in WELCOME. The key is
a random number made at program start: a client that comes back with the key of
a player still in the room takes that player over (same id and standing). It is
never shown to others.

## Server to client

| type | name | fields | |
|---|---|---|---|
| 0x81 | WELCOME | `u16` version, `u16` your id, `u8` mode, `u32` now | |
| 0x82 | REJECT | `u8` code, `text` reason | then the connection is closed |
| 0x83 | PLAYER | `u16` id, `text` name, `craft`, `arms` in use (missing: the server only knows gun 0) | joined or changed; also sent for yourself, with the name and the gun you got |
| 0x84 | LEFT | `u16` id | |
| 0x85 | STATES | `u32` now, `u8` n, n × (`u16` id, `state`) | 30 per second, only states that are new; includes your own |
| 0x86 | MAP | `u8` epoch, `u32` since, `text` current, 3 × `text` candidates, 3 × `u8` votes, `u8` players, `u8` votes needed | |
| 0x87 | RACE | `u8` round, `u8` phase, `u32` at | |
| 0x88 | STANDINGS | `u8` round, `u8` n, n × (`u16` id, `u16` n, `u8` flags, `u32` ms) | sorted, best first |
| 0x89 | BLAST | `u16` id, `u8` old, `vec3`, `u16` targets, `u32` all targets, `look` | old = 1: happened before you joined. Only bit 15 of the `u16` and bit 31 of the `u32`: sent by a client that can't tell, take those within 13 m |
| 0x8a | HIT | `u16` victim, `u16` by | victim was caught by another pilot's blast |
| 0x8b | CHAT | `u16` id, `text` | |
| 0x8c | PONG | `u32` the number, `u32` now | |
| 0x8d | PINGS | `u8` n, n × (`u16` id, `u16` ms) | every 2 s, also when alone |
| 0x8e | SHOTS | `u8` n, n × (`u16` id, `vec3` from, `vec3` to) | shots since the last tick, your own too |
| 0x8f | HURT | `u16` victim, `u16` by, `u8` health left, `vec3` shot from | |
| 0x90 | KILL | `u16` victim, `u16` by (0 = nobody), `u8` shot | shot = 0: crashed; `by` is then who hit it last |
| 0x91 | VITALS | `u8` n, n × (`u16` id, `u8` health, `u8` flags) | after every change. Flags: 1 protected, 2 down |
| 0x92 | RULES | `u16` kills, `u32` ms | what ends a round; once after joining |
| 0x93 | BOTS | `u16` who flies them (0 = nobody), `u8` n, n × (`u16` id, `u8` level) | Dogfight and mini games on a server with bots: after joining and after every change. Levels: 0 easy, 1 medium, 2 hard, 3 ace |
| 0x94 | GAME | `u8` game, `u8` n, n × `u8` votes | Mini games: after joining and every vote. The arena is the current map in MAP |
| 0x95 | SCORES | `u8` n, n × (`u16` id, `u8` team or pen, `u32` points, `u32` best, `u16` value: length of the ribbon in dm, otherwise the points of this series) | Mini games, sorted |
| 0x96 | BALL | `u32` time, `u8` number of the serve, `u8` pause, 2 × `u32` goals, `vec3` position, velocity, spin, `u8` n, n × (`u16` id, `u8` last TOUCH that counted) | |
| 0x97 | GOATS | `u32` time, `u8` n, n × (2 × `i16` x and z in cm, `u8` yaw, `u8` state) | |
| 0x98 | EVENT | `u8` what, `u16` who, `u16` whom, `vec3` where, `u16` n | Mini games: 0 a cut (n: in a row), 1 a goal (n: the team, whom: the pass), 2 a goat is home (n: the pen) |
| 0x99 | TARGETS | `u8` n, n × (`u8` target, `u16` ms ago) | Kamikaze: the targets that are gone just now |
| 0x9a | BLASTED | `u32` targets, `u8` pilots, `u8` why | Kamikaze, to the sender of a BLAST: what it hit. 0 it counted, 1 the round was over, 2 the pilot can't have been there, 3 too far from its last pose |
| 0x9b | FLIGHTS | `u32` time, `u8` n, n × (`u8` target, `i16` dm ahead, `i16` cm/s by which that grows, `i8` dm aside, `u8` turned round, 255 = fully) | Kamikaze, every 100 ms: vehicles that are not where their round has them. Once empty when all are back |
| 0x9c | LAYOUT | `u8` epoch, 2 × `f32` x and z of the middle, `f32` heading from BLUE to ORANGE, `u8` n, n × (`u8` kind, `u8` side, `spot`, `u16` heading × 10000), `u8` ways, for each (`spots`, `u8` n, n × `u16` dm along it where a net hangs), `spots` BLUE starts at, `spots` ORANGE starts at | Front: the field, once per round. `spot` is 2 × `i16` dm from the middle, `spots` is `u8` n and n of them. Kinds: 0 post, 1 jammer, 2 gun, 3 carrier, 4 truck, 5 and 6 decoys of a gun and a carrier. No gun: a server without scouts, interceptors and guns |
| 0x9d | THINGS | `u32` time, `u8` n, n × (`u8` number, `u8` bits, `u16` dm along its way, `i8` dm/s, `u16` whom it aims at) | Front, to each side what it knows. Bits: 1 there, 2 marked, 4 smoke, 8 net or cage open, 16 a decoy and known as one, 32 aims, 64 behind the line |
| 0x9e | FRONT | `i16` dm of the line from the middle (> 0 good for BLUE), 2 × `u8` drones in supply, 2 × `u16` m pushed, `u8` won: 1 BLUE, 2 ORANGE, 3 nobody | |
| 0x9f | GO | `u16` id, `u8` drone, `u8` why | Front: 0 has this drone now; only to the one who asked: 1 wait, 2 none left, 3 this server has no such drone |
| 0xa0 | LINK | `u8` link %, `u8` jamming %, `u16` m of fibre left, `u8` corners it hangs on, `u8` health | Front, to the pilot |
| 0xa1 | DOWN | `u16` id, `u16` by (0 = nobody), `u8` why | Front, the end of a drone: 0 its blast, 1 shot, 2 link lost, 3 fibre torn, 4 crashed, 5 rammed, 6 back home |

Reject codes: 1 other version (update the game), 2 full, 3 bad message, 4 too many
messages, 5 this key connected again. After 1 a client must not reconnect by itself.
The layout of HELLO up to the version and of REJECT never changes, so every
version understands the answer.

## Session

1. Connect, send HELLO; WELCOME, MAP, PLAYER for everyone, RACE, STANDINGS and
   the old BLASTs of this map follow.
2. Load the map. Only send STATE for a map that is loaded, with its epoch; the
   server and other clients drop states of another epoch. The first one tells
   the server that this pilot is ready.
3. A MAP with a new epoch: load that map. Maps only change by vote.
   In every mode the votes are counted again when a pilot leaves or is given up
   after a silence, also in the middle of a Dogfight round: the others may
   be a majority now. A pilot who comes back over a new connection has not left.

There is one room per mode, and all its pilots are on the same map.

**Racing.** Phase 0 waiting (until everybody has loaded the map, at most 20 s) →
1 countdown, `at` is the start → 2 running, `at` was the start → 3 results, `at`
is when the next round begins → 0. Go back to the pad when `round` changes. A
race ends when everybody has finished, 60 s after the first one did, or after
10 minutes. If a second pilot joins while only one is racing, the race starts over.
Standings are ordered by finish time, then gates, then time at the last gate; times
count from the start signal plus penalties. The server refuses gates that go
backwards or come impossibly fast.

**Freestyle.** Nothing but the poses.

**Kamikaze.** The server passes a BLAST on if it is near the sender's last
position, decides which other pilots are caught (8 m) and sends HIT. It goes by what the
sender had on its screen: the place of the other one now, or as long ago as both lines
and the drawing take (0.7 s at most). Two who blow up into each other both get the points. 3 points
for a pilot, 1 for a target; standings use `n` for points.

Nobody is caught at the starting place and for 3 s after leaving it, or until the own
blast; the server sets the flag "can't be caught" in STATES itself. Pilots start on a ring of
14 m around the pad, at `id % 12` × 30°, or at the next place where nobody is.

There are 30 targets: 12 vehicles, 6 target bots, 6 motorcycles, 6 more target bots.
They follow from the map: their round is a function of the time since `since`. Vehicles that flee
from an aircraft leave that place for a while; where to, FLIGHTS says. The server has the
rounds of each map (`server/src/maps/rounds.in`, made like the maps below) and only counts
targets that the blast can have reached. TARGETS lists those that are gone, after
joining and after every blast; BLASTED tells the sender what its blast did.

A round begins with the first pilot there and ends after 8 minutes (RULES: no limit of kills,
and the time). RACE has phase 0, 2 and 3; results stay for 12 s. Then comes the map with the most votes, or the
same one again, always with a new epoch, so without craters.

After a reconnect the old BLASTs come again: skip those
already shown (same position). The last 512 of a map are kept until the map
changes, with their `look`.

0x99 to 0x9b, RACE and RULES in this mode were added without a new version number. Older games
skip them: they work out by themselves where vehicles flee to, so the server allows their
blasts 160 m instead of 15, and a new round is another vote for them. On an older
server a game does it that way too, and shows no rounds.

**Mini games.** Added without a new version number: mode 4, 0x0b, 0x0c and 0x94 to 0x98. A
server from before them answers mode 4 with its default mode in WELCOME; then say so and
leave. Older games never ask for mode 4. VOTE has the number of a game (0 ribbon cutting,
1 drone ball, 2 goat herding, 3 drift chase, 4 dirt bikes); a vote for the one that is on
takes the last one back. The arena is the map in MAP (names of `ARENAS` in
`server/src/room/mini/arena.rs`), a new epoch starts it. What is told of a game is in the
coordinates of its arena, poses in those of the map. Cars and bikes aren't sent: where they
are follows from the time since `since`. Filming isn't reported either, the server works it
out from poses and camera tilt. Rules and checks: [MINIGAMES.md](MINIGAMES.md).

**Dogfight.** Added without a new version number: 0x09 and 0x8e to 0x92 are used
in mode 3 only, and games that don't know mode 3 never get into it. RACE has the
same phases: 0 waiting for a second pilot and for all to load the map (20 s at
most) → 1 countdown, 5 s → 2 running → 3 results, 15 s; then the map with the
most votes, or the same one if there are none (a majority still changes it at
once, at any time). A round ends at 15 kills or after 5 minutes, and is given up
when a pilot has been alone for 20 s. Go to a new starting place when `round`
changes. In STANDINGS `n` is kills and the last field deaths; fewer deaths come
first among equals.

Shots hit at once. The shooter's game finds out what is hit on its own screen
and tells the server, which decides:

- Everybody has 100 health. A hit takes what the sender's gun does at that
  distance: the first number up to `full`, falling evenly to the second at the
  end of the range. SCATTER sends one FIRE for its 8 pellets; the damage is times
  the pellets that hit, 8 at most (for the other guns always 1).
- A shot is ignored, and not passed on, if it comes faster than the gun's rate or,
  in the long run, its heat allow, if the sender is down, if `from` is more than
  6 m + 0.1 s × speed from where it was at that time, if it goes backwards or
  more than 10 m further than the range.

| | gun | damage | full to | range | rate per s (at once) | long run per s (at once) |
|---|---|---|---|---|---|---|
| 0 | BALANCED | 10 to 5 | 100 m | 250 m | 10.5 (5) | 5 (28) |
| 1 | RAPID | 7 to 2 | 60 m | 160 m | 17.5 (7.7) | 7.2 (37) |
| 2 | HEAVY | 34 to 15 | 120 m | 200 m | 2.3 (1.9) | 1.5 (7) |
| 3 | SCATTER | 8 × 5 to 1 | 25 m | 90 m | 2.1 (1.8) | 1.4 (6.3) |
| 4 | LONG RANGE | 20 to 14 | 300 m | 400 m | 3.5 (2.3) | 2.3 (14.8) |

- The gun is the server's to give. HELLO brings the first one; another one, asked
  for with PROFILE, comes when its pilot goes down or a round begins, never in the
  middle of a life, and is as hot as the last one was. PLAYER then tells everybody.
  A game shoots with the gun PLAYER gave it, so on a server that doesn't send one
  it has gun 0, and an old game has gun 0 on every server.
- A hit counts only in phase 2, for a victim that is alive and not protected, if
  `to` is within 4 m + 1 % of the distance + 0.05 s × speed of the victim's
  place at the given time. That time may be at most 1 s ago and not in an
  earlier life.
- A shot through a wall, or from where the sender can't be, doesn't count
  either: see [Checks](#checks).

A STATE with the crashed flag is a death; if the pilot was hit in this life (also
when leaving) whoever hit it last gets the kill. After KILL a game shows its
crash and the crashed flag; the first state without it, 0.8 s later at the
earliest, is the next life with full health. It is protected until 3 s after
taking off (flag 8 gone), 10 s at most, or until its first shot. A pilot who has
been in the menu for 5 s without shooting or being hit can't be hurt.

### Bots

With `MP_BOTS` set, players that are bots join a Dogfight until it has that many
pilots. For every game they are players like others (PLAYER, STATES, SHOTS,
KILL ...) with a name that begins with `BOT `; BOTS only adds who they are, and
a game that doesn't know it plays on all the same.

The server has no flight model, that is in the game. So
one game in the room, the *host*, flies them: it sends their STATE and FIRE
inside of BOT, up to 30 states a second each. The server picks a player who said
it can (HELLO), has loaded the map and has the best ping, and keeps it. If the
host leaves, or says nothing about the bots for 1.5 s, another one is picked and
goes on from the last pose with the same `jump`; health, kills and the round are
the server's and are not touched. If nobody can fly them, they leave. In DRONE
BALL the new host may count the touches of a bot from 1 again, or go on from the
last one in BALL, which older servers need. A new host that never saw where a
bot is may begin with it at a starting place (`ON_PAD`), once.

What a bot does is judged by the rules above, with limits of its own: rate and
heat of the guns, range, place of the shooter, place of the victim,
protection, walls and movement. In addition a bot's STATE is dropped if it is further from the last one
than 90 m/s allow, except from the pad or after a crash. The host gets no
earlier or better picture of the bots than others: it draws them from STATES
like everybody. BOT from anybody else, for an id that isn't a bot, or with
another message in it does nothing.

What a modified host can do: fly the bots badly or well. It can hold them still to
collect kills, let them hunt somebody with a perfect aim (within the rate, range
and damage of the guns), or crash them. Each of
these it could do before with its own aircraft or a second connection, but here
one game does it with up to 7 aircraft, and kills of willing bots come easier
than any before. It can't change health, kills, the round or another
pilot, nor fake a hit where nobody is. Where scores have to mean something, leave
`MP_BOTS` off.

Bots don't count for votes, for `players` in MAP, for the 32 places, in
`/health`, or as a reason to keep a room open: when the last person leaves, they go.

## Checks

The server compares what games say with what is possible. Honest games never notice,
whatever their line does: where something is unclear, it is allowed. No message is
new or different. `MP_CHECK` is `on`, `log` (only noted) or `off`.

**Maps.** `server/src/maps` has the ground, walls, roofs, blocks, rocks and
unbreakable obstacles of each map, exported from the game's own worlds. All of it is
rounded inwards, and what can be broken (trees, crates ...) is left out, so something
that is free in the game is free here. The map in play is read in the background; until
then, and for a map without a file, walls aren't checked.

**Shots** (Dogfight) are ignored and not passed on

- if the way from `from` to `to` is blocked, and also the ways from `from` to the
  middle of the victim at the time it was seen, to 6 points 1 to 1.2 m around it,
  and to its places 150 ms before and after. A line is blocked by 0.3 m
  of a wall, a trunk or the ground, or 0.6 m of blocks or rock; its last 0.3 m don't
  count;
- if `from` is inside of something, or there is a wall between it and the sender;
- from the third in a row whose direction is too far from the nose: 50° (that covers all tilts of the
  camera) and 800° a second, more in a flip or after a blow, for the time to the
  nearest pose.

**Movements** (Dogfight, Kamikaze) are not simulated again. There are only limits
that an honest game doesn't get near:

- top speed and acceleration of each class (`LIMITS` in `server/src/envelope.rs`), at
  least 20 % and 10 % above what the fastest build reaches in a full-throttle dive
  with a gale behind it, and 12 m/s at once for collisions;
- the way between two poses fits their speed and the time, by the clock of the game or
  of the server, whichever is longer. 12 m and 0.12 s are free (the game pushes
  aircraft out of walls), and forgotten at 6 m/s.
  Falling is free above 145 m, where the end of the sky pushes down;
- no way through walls or the ground. One that could have led around them is allowed,
  so this finds less the rarer the poses are. On the real places (Landwasser, Étretat,
  Petra, Rüdersdorf) it is only noted, because the game itself lets an aircraft slip into a rock now
  and then; shots are checked there like everywhere. Kamikaze: not within 30 m of a blast,
  there may be a hole;
- a leap only to a place within 160 m of the pad, and only after a crash, from
  the pad, once in the first 10 s of a round, or after 1.2 s of silence. Who starts
  again at will (from the menu, or with another kind of aircraft) stands on the pad and
  does no damage for 2 s. The first pose
  after joining may be anywhere, because a game that lost its connection flies on;
- Kamikaze: a BLAST is where the pilot can be by then.

After an impossible movement nothing the pilot does counts for 2 s, or as long as
the flight would have taken (10 s at most): no shots, no hits, no points. A BLAST is
still passed on, so that all have the same holes, but hits nothing. Nobody is thrown
out. The log gets a line per pilot with something new, every 10 s at most. In Racing
movements are only noted, Freestyle and HTTP pilots aren't checked.

**What is still possible** for a modified game: aim by itself, show pilots behind walls,
fly as well as its class can or some way beyond, claim to be another class, claim a
crash (that costs a death), hit somebody who is less than 4 m behind the edge of a
wall, and pass through thin walls by leaving out poses.

## Older games (HTTP)

`POST /sync /leave /vote /vote/set /blast`, `GET /vote /vote/roll /blasts`,
each with `?mode=`, answer as they did before version 2. These pilots are
players of the same rooms, so both kinds see each other, vote together and
share one list of blasts. What HTTP cannot carry is filled in: their blasts are
CLASSIC, they are called
`PILOT 1A2B`, fly a grey 5", and their speed is computed from the positions.
Races don't wait for them and the results leave them out, and no HIT is sent
for them. They are gone after 5 s without `/sync`.

## Limits

32 players per room, 512 connections, 32 per address (an IPv6 /64 counts as
one). Messages beyond 60 states, the shots above, 10 others per second and roughly one chat line
per second are dropped; far more than that, or 20 malformed messages, end the
connection. So does 30 s of silence. States for a slow client are replaced by
newer ones, not queued; one with 512 other messages waiting is disconnected.
Names are at most 16 characters, chat 80; control and invisible characters are
removed, and a name already taken gets a number.
