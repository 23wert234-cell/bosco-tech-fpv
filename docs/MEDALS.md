# Medal times

Every race has six times, in seconds from GO to the last gate.

| Medal | Time |
|---|---|
| LEGEND | 1.6 x the fastest lap flown by a program |
| DIAMOND, PLATINUM, GOLD | equal steps (each the same share longer) from LEGEND to SILVER |
| SILVER | the lap of the demo pilot, who flies carefully |
| BRONZE | 15 % more than that; everybody who finishes gets it |

All are rounded up to half a second. `race_laps` in data/worlds.json has the laps
of the demo pilot, `race_fast` the fastest ones.

## The way to the first gate

The clock used to start at the first gate. Since it starts at GO, the way there comes on
top: `way_in` in data/worlds.json has the seconds from GO to the first gate, for the demo
pilot and for the fastest lap. The first is added to the demo pilot's lap, the second to the
fastest lap, before the medals are worked out as in the table. So LEGEND has 1.6 x the
quickest way there on top, SILVER all of the demo pilot's, and those between lie between.
Where there is no fastest lap (Gravel Canyon) every medal has all of the demo pilot's way on top.
A challenge's target has grown so much that GOLD has all of the demo pilot's way as well.

A flight that earned a medal before earns it now, if it takes no longer to the first gate
than that; `nobody_loses_a_medal_to_the_clock_from_go` checks every course. (`race_laps`
had the demo pilot's way in it already, which was generous, and stays as it is.)

## The fastest lap

`src/fast_lap.rs`, with the drone a new player gets (5", 720 g, 42 N of
thrust) and the default wind:

1. A line through all gates is searched for: a smooth curve that may pass each
   gate anywhere in its opening, 0.75 m from its bars, and keeps 0.5 m from
   everything that stands there. It begins on the way of the demo pilot, which
   is free, and is bent as long as that makes the lap shorter.
2. How fast that line can be flown follows from the thrust: it has to carry the
   weight, bend the way, beat the drag, and what is left speeds up or brakes.
   The drone can't turn faster than its rates (1260 degrees a second).
3. A pilot made of a few lines of code then flies it with the sticks, through
   the physics of the game. Where it touches something or misses a gate it gets
   slower on the way there, until a lap is clean. Only such a flown lap counts,
   so every time is proven to be possible.

Small changes, like half a degree of the wind, move these laps by up to 3 %.
They are only worth writing down again after a larger one.

## Why 1.6

The program knows the best line and reacts at once; a person does neither. 1.6
is a choice, not a measurement. What speaks for it: it is as fast as the
hardest bot would be on the same line with its limits (25 m/s, 54 degrees of
lean), 0.90 to 1.16 times its time, 1.04 in the middle. The mean speeds are 14
to 28 m/s, and the time is 0.28 to 0.42 of the demo pilot's.

No time is shorter than the one that was there before (6.9 to 21.2 s for every
race), so nobody loses a medal. The five races of Gravel Canyon had times of
their own already and keep them.

The motors and packs of the quads became more real after that (docs/DRONES.md).
All laps were flown again: the fastest ones took 0.91 to 1.05 times as long as written here, in the
middle 0.995, so the medals stayed.

## Again after a change

After a change of the physics, a course or the drone of new players:

    cargo test --release demo_laps -- --ignored --nocapture
    cargo test --release fast_laps -- --ignored --nocapture

`LAPS=<world>` does one map. The table of the demo pilot goes on with a fresh
pack where its small drone's is too small: three races of Palos Verdes.
