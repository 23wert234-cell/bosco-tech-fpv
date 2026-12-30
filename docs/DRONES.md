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
| 0 | 65 mm whoop | 24 g | 4.0 | 44 km/h | 31 m/s | 7.6 min | 5.8 min |
| 1 | 75 mm whoop | 38 g | 4.2 | 47 km/h | 33 m/s | 11.7 min | 8.9 min |
| **14** | **85 mm whoop** | 70 g | 4.4 | 52 km/h | 36 m/s | 13.5 min | 10.2 min |
| 2 | 2" toothpick | 85 g | 5.0 | 59 km/h | 41 m/s | 13.5 min | 10.0 min |
| 3 | 2.5" cinewhoop | 155 g | 4.9 | 62 km/h | 43 m/s | 16.2 min | 11.8 min |
| **20** | **3" ultralight** | 135 g | 5.3 | 59 km/h | 42 m/s | 13.9 min | 10.3 min |
| 4 | 3" micro | 249 g | 5.7 | 69 km/h | 48 m/s | 12.7 min | 9.1 min |
| **21** | **3.5" ultralight** | 210 g | 5.0 | 60 km/h | 42 m/s | 17.1 min | 12.6 min |
| **15** | **3.5" cinewhoop** | 520 g | 4.8 | 61 km/h | 40 m/s | 10.6 min | 7.8 min |
| **22** | **4" ultralight** | 240 g | 5.0 | 61 km/h | 43 m/s | 19.4 min | 14.5 min |
| **16** | **4" freestyle** | 420 g | 5.8 | 72 km/h | 49 m/s | 10.8 min | 7.7 min |
| **23** | **5" ultralight** | 245 g | 5.2 | 65 km/h | 45 m/s | 18.8 min | 13.9 min |
| 5 | 5" realistic | 720 g | 5.9 | 74 km/h | 48 m/s | 8.4 min | 6.0 min |
| 6 | 5" classic | 1.25 kg | 3.8 | 65 km/h | 35 m/s | 6.1 min | 4.5 min |
| **17** | **6" long range** | 950 g | 5.4 | 75 km/h | 45 m/s | 10.0 min | 7.1 min |
| 7 | 7" long range | 1.65 kg | 3.8 | 70 km/h | 35 m/s | 10.0 min | 7.3 min |
| **18** | **8" long range** | 2.10 kg | 3.8 | 71 km/h | 31 m/s | 11.7 min | 8.5 min |
| 8 | X-class | 3.20 kg | 4.0 | 71 km/h | 24 m/s | 7.0 min | 5.1 min |
| **19** | **10" cinelifter** | 4.60 kg | 4.0 | 71 km/h | 24 m/s | 12.4 min | 9.1 min |

The test `new_sizes_fit_in_between` (`src/phys_tests.rs`) prints this table and
checks that the figures rise and fall with the size.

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
formula of throttle and airspeed. The later sizes follow the older ones there, so that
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
