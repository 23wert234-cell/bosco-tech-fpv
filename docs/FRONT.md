# Front

Kamikaze as a game with two sides, both invented: BLUE (a circle) and ORANGE (a triangle).
Each side has dugouts behind its end of the field. Who destroys what the other side needs pushes
the front line towards it. The free-for-all from before is still there as CLASSIC (mode 2);
FRONT is mode 5. All crews are machines like the target bots, nobody is hurt. Every number
here is a rule of this game and comes from balancing it, not from anything real.

The server decides everything that counts: `server/src/room/front/`. The game has the same files
in it for SOLO and to show the link; it draws, sounds and steers in `src/front/`.

## A round

Everybody starts at a dugout of the own side, picks a drone and takes off. A drone is used up by
its attack, the next one is ready 2 s later. The round ends when the front reaches a side's
dugouts, or after 9 minutes: then the side that has gained ground wins (less than 3 m: a draw).
12 s of results, then the map with the most votes. New pilots go to the smaller side, bots
fill up both (`MP_FRONT_BOTS`, 12 pilots together) and make way for people.

The field is 300 m long and as wide as the land allows, laid by the server over flat and free
ground around the pad of the map. It is told in LAYOUT, so all see the same. Which side gets which
end is drawn by lot for each round. BlockWorld has no Front, its ground is not the same for
all, and neither have maps of real places (Paris, Petra, Landwasser, Étretat, Rüdersdorf).

| Thing, for each side | | push |
|---|---|---|
| 4 POSTS | dug in under a net, open at the back; holds its stretch of the line | 9 m |
| 2 JAMMERS | radio drones lose the link near one, 75 m | 7 m |
| 2 GUNS (later) | shoot at drones within 80 m that they see; lamp and tone 1.5 s before the first shot | 5 m |
| 2 CARRIERS | in a cage; drive to the line and push it 5 m if they get there | 8 m |
| 2 TRUCKS | bring drones to the dugouts | 5 m |
| 2 DECOYS | look like a gun and a carrier, are worth nothing | 0 |

What was destroyed is replaced after 45 to 60 s, behind the line. Vehicles drive in
convoys along cover, and stop under nets and trees when a drone is near. A carrier that is chased
makes smoke once: marks on it are lost.

## Supply

A side begins with 30 drones and has 40 at most. A launch takes one, a FIBRE drone two. A truck
brings 4 to 12, more for more pilots; one comes by itself every 9 s with six pilots on a side
(more often with more), so that nobody waits for ever. With none left
the launch waits for the next one.

## Drones

| | for | link | |
|---|---|---|---|
| RADIO | attack; the own aircraft | radio | as light and fast as it is |
| FIBRE | attack where there are jammers | fibre, 600 m | 24 m/s at most; the fibre tears at the 6th corner it is pulled around |
| SCOUT (later) | marks for the others; any quad or plane | radio, better | no charge; back at the dugout it costs nothing |
| INTERCEPTOR (later) | rams drones | radio | catches what is within 7 m, others 3 m |

**Radio link.** 100 % at the dugout, falling with the square of the way to 0 at 420 m; 30 % less
with a hill or a house in between, and less the nearer a jammer is. Below 45 % static, below 20 %
dropouts; at 0 for 1.5 s the drone is lost. A fast, straight dive at a jammer gets through,
hanging about next to it does not. The server works out the same and says when a link is gone.

**Hits.** A blast destroys what is within 4 m of its side. A net holds one from outside (the second one tears it
open); the way in is at the back. A cage holds one too, but not from behind (60° either side) or
after a first hit. A blast takes drones within 3 m along, of the other side only.

**Scouts** mark what they look at for 1 s within 130 m, with nothing in between. The mark is for
the own side, on map and flight display, for 20 s. Who hits something marked shares the points with the scout.
A decoy seen from within 30 m is known as one.

Points for pilots: what the thing pushes, 3 for a drone, 1 for a mark and a half of what
becomes of it. They decide nothing, the line does.

## Messages

Added without a new version number, like the mini games. A server from before answers mode
5 with its default mode; then the game says so and offers CLASSIC. Mode 2 has new messages
too; older games skip what they don't know.

| | | |
|---|---|---|
| 0x0d LAUNCH | to the server | `u8` kind: ready on the pad, I want this one |
| 0x9c LAYOUT | to clients | the field (middle, heading, length, width), then things (kind, side, place, yaw, net) and ways of the vehicles; once per map |
| 0x9d THINGS | | clock, then those that changed: number, state, place on its way, speed, smoke, mark |
| 0x9e FRONT | | line, supply and pushes of both sides, the winner |
| 0x9f GO | | who starts with which drone, or why not yet |
| 0xa0 LINK | | fibre left and corners; |
| 0xa1 DOWN | | the end of a drone and why |
| 0x95 SCORES, 0x87 RACE, 0x89 BLAST, 0x8e SHOTS, 0x8f HURT | | as in the other modes |

BLAST to the server has an empty mask: what it hit is the server's to say. Checks of movement are
those of Kamikaze and Dogfight, with the limits of the drone that was launched.

## Releases

First: everything but scouts, interceptors, guns and decoys of guns, on the maps there are. They are in
the code and the messages already, `more` in `server/src/room/front/mod.rs` switches them on, and
a game offers them when the field has guns. Until then all know where posts and jammers are.
Second: those. Later: a map of its own (fields, tree lines,
a ruined village), if the mode is liked.
