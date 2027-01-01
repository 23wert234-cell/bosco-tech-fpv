# Aircraft: sizes and figures

![All quadcopters at true scale](drones/sizes.jpg)

True scale. From the front, left to right: 65, 75 and 85 mm, 2", 2.5", 3" ultralight, 3" micro;
3.5" ultralight and cinewhoop, 4" ultralight and freestyle, 5" ultralight; 5" realistic and
classic, 6", 7"; 8", X-class, 10".
Pictures of each and of the planes: [drones/](drones/all.jpg).

## Quadcopters

The garage lists them by size. The number is the class, `BOSCO_CLASS=<n>`; it is in
saved files and online and never changes, new ones go to the end of the list.
Top speed is level at 45 degrees of lean, climb after 3 s of full throttle, both
in still air. Hovering and cruising (28 degrees of lean) go from a full pack to an empty one.
Weight is with the battery and without the action cam, but for the ultralights, whose name
has the weight they start with, camera included; their flight figures are without it too.

| No. | Name | Weight | Thrust to weight | Top speed | Climb | Hovers | Cruises |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | 65 mm whoop | 24 g | 4.0 | 44 km/h | 30 m/s | 8.3 min | 5.5 min |
| 1 | 75 mm whoop | 38 g | 4.2 | 48 km/h | 33 m/s | 12.1 min | 8.0 min |
| **14** | **85 mm whoop** | 70 g | 4.4 | 52 km/h | 36 m/s | 14.6 min | 9.5 min |
| 2 | 2" toothpick | 85 g | 5.0 | 59 km/h | 41 m/s | 15.7 min | 10.0 min |
| 3 | 2.5" cinewhoop | 155 g | 4.9 | 62 km/h | 43 m/s | 17.7 min | 11.4 min |
| **20** | **3" ultralight** | 135 g | 5.3 | 59 km/h | 42 m/s | 16.2 min | 10.5 min |
| 4 | 3" micro | 249 g | 5.7 | 70 km/h | 49 m/s | 15.7 min | 9.7 min |
| **21** | **3.5" ultralight** | 210 g | 5.0 | 60 km/h | 42 m/s | 19.4 min | 12.3 min |
| **15** | **3.5" cinewhoop** | 520 g | 4.8 | 62 km/h | 41 m/s | 11.6 min | 7.4 min |
| **22** | **4" ultralight** | 240 g | 5.0 | 62 km/h | 43 m/s | 21.6 min | 13.8 min |
| **16** | **4" freestyle** | 420 g | 5.8 | 73 km/h | 50 m/s | 13.2 min | 8.2 min |
| **23** | **5" ultralight** | 245 g | 5.2 | 64 km/h | 44 m/s | 20.8 min | 13.3 min |
| 5 | 5" realistic | 720 g | 5.9 | 75 km/h | 50 m/s | 10.1 min | 6.2 min |
| 6 | 5" classic | 1.25 kg | 3.8 | 66 km/h | 37 m/s | 5.6 min | 3.7 min |
| **17** | **6" long range** | 950 g | 5.4 | 77 km/h | 49 m/s | 11.0 min | 6.8 min |
| 7 | 7" long range | 1.65 kg | 3.8 | 73 km/h | 39 m/s | 8.8 min | 5.7 min |
| **18** | **8" long range** | 2.10 kg | 3.8 | 74 km/h | 37 m/s | 9.9 min | 6.4 min |
| 8 | X-class | 3.20 kg | 4.0 | 77 km/h | 35 m/s | 6.1 min | 3.9 min |
| **19** | **10" cinelifter** | 4.60 kg | 4.0 | 77 km/h | 35 m/s | 10.7 min | 6.8 min |

The test `new_sizes_fit_in_between` (`src/phys_tests.rs`) prints this table and
checks that the figures rise and fall with the size.

## Stick, motors and battery

![Thrust and current against the stick, before, now and on test benches](pr/throttle.jpg)

All quads share the formulas of `src/power.rs`; the planes have their own.

| 5" realistic, full pack | In the game | Real ones | From |
| --- | --- | --- | --- |
| Thrust at half stick, share of full | 44 % | 37 to 45 % | bench 1, 2 |
| Current at full throttle | 108 A held, 117 A in a climb | about 120 A in a punch, 80 to 160 A at most | 3, 4 |
| Voltage lost there | 2.3 to 2.5 V | 2.5 V | 3 |
| Current in a hover | 7.8 A | about 5.5 A at 650 g | 3 |
| Cell at rest, half full | 3.82 V | 3.8 to 3.85 V | 5, 6 |
| Full throttle with 25 % left | 81 % of a full pack's | | |

- **Motors.** A propeller loads its motor with the square of its speed, so towards the
  top more stick makes less and less speed. Thrust goes with the square of the speed, current
  with its cube, both with the square of the voltage.
- **Resistance.** 3.6 mΩ a cell for 1300 mAh with leads and plug (source 3 has 3.5), half
  of that for twice the size. Small quads have thin leads and tiny plugs: a 65 mm whoop loses 4 V in
  a punch, an 8" less than 1 V. Most of a sag is there at once, so the voltage follows within 0.1 s.
- **Battery at rest.** Down quickly from 4.2 V, long nearly level between 3.9 and 3.7 V, and a
  cliff below 10 %: the middle of the published tables (5, 6).
- **`rated_v`** is the pack voltage at which a class makes its `max_thrust`. It is chosen so that
  a punch and the climb stayed about as they were before the packs got real. From 7" up that
  was not possible: their packs used to sag by 5 to 9 V, which no such pack does, so they now start a little
  softer and climb faster.
- **Six cells for all.** The OSD shows every quad as if it had six cells. So the current of a small one
  is not what a real 1S whoop draws, but the flying time and the share of voltage it loses are.

A pack lasts the 5" realistic about 10 minutes in a hover, about 2.5 to 3 minutes in freestyle and one minute
at full throttle. Each race of the game can be flown on one pack with it: the fastest laps take
16 to 90 % of it, half of them less than 30 %.

Sources, read in December 2026:

1. MEPS NEON 2207 V2 1950KV with SZ5145 propellers at 25.2 V, in steps of 10 %: <https://dronemotors.la/motors/meps-neon-2207>
2. Five33 Headsup 2207 with HQ 5x4.3x3, in steps of 25 %: <https://www.miniquadtestbench.com/assets/components/motordata/motorinfo.php?uid=287>
3. FPV Handbook, a 650 g build with its battery: <https://fpvhandbook.com/docs/builds/freestyle-5inch/>, <https://fpvhandbook.com/docs/roadmap/module-6/>
4. Peak currents by size: <https://fpv-db.com>
5. Voltage at rest: <https://vbatpower.com/reference/battery-voltage-soc/>, <https://azizbench.com/battery-voltage-chart/li-ion-1s/>
6. The same, measured for battery gauges: <https://www.analog.com/media/en/technical-documentation/design-notes/characterizing-a-lithiumion-li-cell-for-use-with-an-opencircuitvoltage-ocv-based-fuel-gauge.pdf>

`cargo test --release power_table -- --ignored --nocapture` prints the curve and the figures.

## Where the figures of the later ones come from

The values are rounded from what makers, shops and reviews publish about
ordinary builds of the size, not copied from one model. Where such figures were
missing or did not agree, the value lies between the neighbouring classes.

- **85 mm whoop.** Published: about 42 to 44 g without a battery; a 2S pack of
  450 mAh adds an estimated 25 g. So 70 g. No thrust was published; four motors of that size
  at 75 g each give 3.05 N, a ratio between the 75 mm and the 2".
- **3.5" cinewhoop.** Published: 465 to 583 g with a 6S pack of 1100 mAh, 4 to 12
  minutes in the air. So 520 g and 1100 mAh. The ducts cost speed: more drag than the
  4" and a lower ratio, like the 2.5" against the 3".
- **4" freestyle.** Between 3" and 5": weight goes with roughly the square of the
  propeller (250 g × (4/3)² = 444 g). Nearly the ratio of the 5".
- **6" long range.** Between the 5" and the 7": a light 5" frame with longer arms, a GPS
  and a 2000 mAh pack.
- **8" long range.** The 7" grown by a class: 2 kg of thrust a motor,
  a 5000 mAh pack for the way out and back.
- **10" cinelifter.** Published: motors for 9" and 10" propellers are sold with 4.5 to
  5.2 kg of thrust at most, a bare 10" build weighs 2.5 to 3 kg, a 6S pack of 8000 mAh over 1 kg.
  With a film camera on top 4.6 kg; 180 N is 4.6 kg a motor.

Two things are the game's and not the hobby shop's, for all quads alike: the top
speed, which its drag keeps well below that of real racers, and the flight time, from one
formula of motor speed, voltage and airspeed. The later sizes follow the older ones there, so that
no size is a cheat.

How fast the motors follow the stick (`motor_spool`) and how heavy the airframe
is to turn grow with the size; the wash, the crash, the hit box, the sound and
the damage come from the same formulas as for all others, out of weight, thrust and size.

Best times and ghosts are shared by all quads, whoops and X-class alike; planes
have their own.

### The ultralights

Small stacks, arms like pencils, light motors and small packs. Published: a 4" one of 130 g
that takes 4S packs of 850 mAh, 5" ones of 219 g with 650 mAh and 248 g with 850 mAh, 4 to 6
minutes when flown hard, over half an hour when built for nothing but endurance. With a camera
that leaves 135, 210, 240 and 245 g. Against the heavy one with the same propeller: motors that
follow sooner, less top speed, a punch that carries less high because there is
less weight behind it, and 1.4 times the push from the wind (`wind_give`).

## Under 250 g

The garage shows `UNDER 250 g` or `250 g OR MORE` beside the weight. It goes by the drone as
built: frame, motors, battery and camera as chosen, the figure after MASS. With the parts
everybody starts with (action cam, 1300 mAh class pack; the 3" micro starts without the
camera, `CLEAN FPV`, and keeps a camera choice of its own):

| Drone | As it starts | Parts that take it to 250 g or more, one at a time |
| --- | --- | --- |
| 65 mm, 75 mm, 85 mm whoop | 26, 42, 77 g | none |
| 2" toothpick | 94 g | none |
| 2.5" cinewhoop | 171 g | none |
| 3" ultralight | 135 g | none |
| 3" micro | 249 g | either camera (275 g with the action cam), deadcat or cinewhoop frame, 1800 or 2600 mAh pack |
| 3.5" ultralight | 210 g | 2600 mAh pack |
| 4" ultralight | 240 g | cinewhoop frame, 1800 or 2600 mAh pack |
| 5" ultralight | 245 g | deadcat or cinewhoop frame, 1800 or 2600 mAh pack |

All others are 250 g or more with any parts. `LIST` in the garage limits its
drones to those under 250 g with the parts chosen.

## Online

Games and servers from before the later sizes don't know them. They get the
nearest older quad (85 mm: 75 mm, 3.5": 2.5", 4" and 6": 5" realistic, 8": 7", 10": X-class,
ultralights: 3" micro for 3" and 3.5", 5" realistic for 4" and 5"),
always with its LEDs off. See `craft` in [PROTOCOL.md](PROTOCOL.md).
