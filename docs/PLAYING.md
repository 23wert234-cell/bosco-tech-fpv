# How to play

Controls, menus, settings and rules. Back to the [README](../README.md).

## Controls

- Gamepad or radio (standard Mode-2 layout: left stick throttle + yaw,
  right stick pitch + roll), or keyboard: W/S throttle, A/D yaw, arrow keys
  pitch and roll.
- Phone or tablet (browser version): the left thumb has throttle and yaw, the
  right one pitch and roll, and the throttle stays where you leave it. Stick
  mode 1-4, size and visibility are in OPTIONS > CONTROLS > TOUCH STICKS.
- Bluetooth controllers and radios work as well: pair them in the system's
  settings, then press a button in the game.
- `C` switches first-person / chase camera, `V` angle / acro mode, `R` puts
  the drone back on its feet.
- `B` and `X` cycle the wind strength and the control rates in flight.
  Wind: CALM (0.1 m/s), LIGHT AIR (0.9), LIGHT BREEZE (2.0, as set at first),
  FRESH BREEZE (9.4). Rates, from quick to slow: RAPID, SPORT (as set at
  first), NEUTRAL, CRUISE, CINEMA, TRAINER.
- `Esc` pauses in flight. The keys of the menus are [above](#menus-and-settings).

### Flying the wings

The five fixed-wing planes (DRONE > GARAGE) use the same sticks, but they
only stay up while air flows over the wing:

- Raise the throttle past a third and the launcher throws the plane into the
  air. After a landing, close the throttle first; the yaw stick then turns the
  launcher.
- Angle mode is the easy way in: roll sets the bank, pitch the climb. In acro
  the sticks set turn rates, as far as the control surfaces can deliver them.
- Never flown a plane? Take the TRAINER 1400mm: it is slow, stalls gently
  straight ahead, and in acro it levels itself when you let go of the sticks.
  Like the bush plane it has wheels and rolls off a level strip by itself.
- Too slow, or pulling too hard, and the wing stalls: STALL flashes and the
  picture shakes. Let go of the stick and add throttle.
- The speed on the display is airspeed, with the climb rate below it.
- The cockpit warns you, see below.
- A slow, level belly landing is fine. Wing tips and noses break.
- `H` (return to home) flies the plane back and circles over the pad.
- Best times and ghosts are kept apart from the multirotors'.

### Cockpit alarms

The planes have warning sounds in two sets, in the style of Boeing and in the
style of Airbus cockpits: COCKPIT ALARMS in OPTIONS > SOUND (`BOEING`, `AIRBUS`
or `OFF`), with a VOLUME of their own. Changing a row plays a sample.
The multirotors have none. Only the most urgent one is heard, in this order:

| Reason | Boeing | Airbus |
|---|---|---|
| the wing stalls | stick shaker | cricket, "stall, stall" |
| hitting the ground in about half a second | whoop whoop, "pull up" | "pull up, pull up" |
| a slope or cliff ahead | "terrain, terrain" | same |
| sinking too fast for the height | "sink rate, sink rate" | same |
| 12 % above the top speed in level flight | clacker | repeating chime |
| battery empty; damaged by a crash (once) | fire bell | repeating chime |
| steep bank, sinking, nobody turning or rolling | "bank angle, bank angle" | same |
| height lost again right after a launch (not on a course) | "don't sink, don't sink" | same |
| landing: 5, 4, 3, 2 and 1 m above the ground | "fifty" to "ten" | same, with "retard" |
| return to home switched off | wailer | cavalry charge |
| battery below 12 %, below 5 % | four beeps | single chime |

The ground warnings look along the flight path, not at the height: fast and low
between the gates is fine, too steep a dive is not. They know the ground, water
and the blocks of Block World, but not buildings, trees or gates.

Nothing in `assets/alarms` is a recording of a cockpit or comes from another
program. `tools/alarm_sounds.py` computes the rattles, bells, chimes and tones
and has the words spoken by two open [Piper](https://github.com/OHF-Voice/piper1-gpl)
voices, then sent through a small loudspeaker: `en_US-norman-medium` (public
domain; trained from scratch on public domain LibriVox readings) and
`en_US-joe-medium` (CC0 data and a CC0 base voice). Boeing and Airbus are
trademarks of their owners, who have nothing to do with this game.

### Screenshots, video and replay

| Action | Key | Saved to |
|---|---|---|
| Screenshot | `F12` | `data/screenshots` |
| Start or stop recording | `F9` | `data/videos` |
| Save the last moments | `F10` | `data/replays` |

Set your own keys or pad buttons in OPTIONS > CONTROLS; only the
guns have a pad button at first. `F10` needs SAVE CLIP switched on in OPTIONS > CLIPS & UPDATES. It is
off by default because it keeps recording while you fly. Videos are AVI files,
or MP4 if `ffmpeg` is installed, and have no sound.

## First launch

The game asks what you fly with: GAMEPAD, FPV RADIO or SKIP (keyboard). Then
follow the arrows with the sticks, so that it knows which axis is which and
which way it goes, and lead both sticks round their edges. Begin with the
throttle of a radio all the way down; it may stay up after its arrow. BACKSPACE
goes back a page, and a controller that comes loose goes on where it was when
it is plugged in again. You can do it later: OPTIONS > CONTROLS > RECALIBRATE.
A new kind of controller is offered the same page once.

**Radios with EdgeTX or OpenTX** (RadioMaster, Jumper, FrSky and others): switch
the radio on, plug it in and choose USB JOYSTICK (HID) on its screen. In MODEL
SETUP > USB JOYSTICK the mode has to be CLASSIC; ADVANCED only sends the
channels that are set to AXIS there, and with none the game finds a radio
without sticks and says so. The first eight channels count, and the first four
have to be the sticks. Without a calibration they are taken as aileron,
elevator, throttle and rudder. There is no thrust until the throttle was all the
way down once. Of several controllers one steers: the one you last took hold of
in the menu, never another one in flight.

## Menus and settings

![OPTIONS before and now](pr/menus.jpg)

The tabs are at the top, what they have is at the left, and its rows are beside
it. The line at the bottom says what the picked row does.

| Tab | |
|---|---|
| HOME | QUICK RACE, TRAINING, WHAT'S NEW, UPDATE |
| SOLO | FREESTYLE, PLACE TO START, RACE, RANDOM RACE, RANKED, GHOSTS, DOGFIGHT, MINI GAMES, CUSTOM GAMES |
| MULTIPLAYER | the five servers, PILOT NAME, SERVER ADDRESS |
| DRONE | GARAGE, DOGFIGHT LOADOUT, KAMIKAZE LOADOUT |
| CREATE | MAP EDITOR, TRACK EDITOR |
| OPTIONS | PICTURE, CAMERA & GOGGLES, SOUND, CONTROLS, SCREEN & TEXT, FLIGHT & CRASHES, WORLD, CLIPS & UPDATES |

| | Row | Change | Open | Back | Next tab | Next page of settings |
|---|---|---|---|---|---|---|
| Keyboard | W S, up down | A D, left right | Enter | Esc | Tab | Q E |
| Mouse | click, wheel | click; `<` goes back | click | click at the left | click | click at the left |
| Gamepad | left stick or cross, up down | left right | A | B | shoulder buttons | |
| Radio | pitch | roll | yaw right | yaw left | | |

While you fly on a server the sticks go on flying behind the menu; there only
the buttons and the cross of a gamepad work in it. Settings are kept in
`options.json` next to the game.

## Landing

A quad stands on the ends of its four arms, a whoop on the ducts round its
props, and it lands the same way on grass, rock, roofs and decks:

- Below about 1 m/s it settles. From 1 to 3 m/s it takes a few small hops, on
  grass, sand and snow hardly any.
- Tilted, it touches with one edge first and turns down onto its feet.
- Fast and flat it slides until friction has stopped it: from 15 m/s about 18 m on
  concrete, 14 m on grass.
- Fast and nose down it slides on hard ground; on grass, sand and snow the front
  digs in and it goes over. If it ends up on its back, turtle mode turns it over.

What counts as a crash has not changed.

![Three landings on gravel: flat, fast and nose down](pr/landing.jpg)

## Place to start

![The map from above with the chosen place, and the flight that starts there](pr/spawn.jpg)

In freestyle, in the training and on custom maps a flight can start anywhere on
the map, not only on the pad. SOLO > PLACE TO START picks a map and the place
before the flight; PLACE TO START on the pause screen (`P`) does it on the way.

The map is seen from above. A click or a tap picks the place, dragging moves the
map, the wheel or two fingers zoom.

| | Place | Direction | Zoom | Fly / back |
|---|---|---|---|---|
| Mouse | click | hold the right button | wheel | the buttons |
| Keyboard | W A S D, arrows | Q, E | + -, page up / down | Enter / Esc |
| Gamepad | right stick | left stick, sideways | shoulder buttons | A / B |
| Phone | tap | < TURN > | two fingers, - + | the buttons |

- START HERE (`H`) takes the drone's own place, BACK TO THE PAD (`P`) the pad.
- A flight starts on the ground or on a flat roof, never in water, a wall, a tree
  or outside the map: if there is no room, the nearest free place is taken and
  shown. Aeroplanes also need a free way for their launch.
- Every map keeps its place, in `starts.json`. The way back after a crash and RTH
  lead there too.
- It works on freestyle servers. Races, challenges, ranked flights and all combat
  keep their own starts, so times and records mean what they did.

## The clock

A race is timed from GO, online and alone, on every course and on your own maps.
Nobody can leave before it: the drone is held on its pad. The lamps of the start
arch count down with it. The way to the first gate counts, and that gate is one
like all others. Starting over means the countdown again. Freestyle and the training
have no countdown: they are live at once.

Gates have no collision. You, planes and bots fly through bars, legs, flags and signs
without a bump. But a gate counts only if the middle of the aircraft goes through its
opening, the right way, or at most 30 cm beside it, as before. Further out the screen says GATE 5
MISSED, and it has to be flown again. Buildings, poles and trees of the map are solid.

Times from before this rule were measured from the first gate. They stay on the disk and are
shown with FROM GATE 1 as long as the new list has room. They don't count as a best time to
beat. Until you have set one, your old ghost flies from the first gate on, which it passes
together with you. Medal times have grown by the way to the first gate ([how](MEDALS.md)).

![The gates before and now](pr/gates.jpg)

## After a crash

A quad stays where it falls, as in reality, and the clock runs on:

1. Throttle down. Until then the motors stay off.
2. If it lies on its back, push the roll or pitch stick: the motors turn it over.
3. Take off again. There is no other penalty than the time that took.

If it is stuck, or you don't want to, hold BACKSPACE (left shoulder button on a
gamepad, START on a touch screen, or throttle down and full yaw on any
controller or radio) to go back to the start pad, or to your
[place to start](#place-to-start). Gates you passed stay passed
and the clock runs on. In a race it costs 2 s, and if the next gate is nearer to
the pad than to you, also the time for the metres saved at 8 m/s, so that a crash
is never a short cut. The price is on the screen: BACK TO START +7.4 s. The key
and the button can be changed in OPTIONS > CONTROLS. This happens by itself only if the quad is lost in
water or falls out of the world. Aeroplanes can't take off from a wreck and always go back to
their launch, for the same price.

OPTIONS > FLIGHT & CRASHES > AFTER A CRASH: QUICK puts you back into the air at the
last gate for 2 s, as earlier versions did. Races online are REAL for everybody,
whatever is chosen; Freestyle online is as you choose. A light crash (below 10 m/s into
what is hit, where no prop cracks) holds you up in neither: REAL lets you fly on or turn over at
once, QUICK puts you back at the gate at once and adds the 1.5 s of a crash to its 2 s on the clock, so a race
takes as long as before. The third within a few seconds is a normal crash, and so is
every one of an aeroplane. Dogfight and Kamikaze always have
their own respawn.

CRASH REPLAY, the row below it, shows a crash from outside. OFF keeps your own view, FPV or
chase; everything else, the time it takes too, is the same. It has nothing to do with
SAVE CLIP, the key that saves the last moments as a video.

## Graphics settings

On a Linux laptop with built-in graphics and an NVIDIA card (NVIDIA's own
driver) the game uses the NVIDIA card. GRAPHICS CARD at the end of VIDEO
SETTINGS switches to POWER SAVING, the built-in one, from the next start on,
and shows the card in use. If you set `__NV_PRIME_RENDER_OFFLOAD`,
`__GLX_VENDOR_LIBRARY_NAME` or `DRI_PRIME` yourself, nothing is changed.

![The campus before and after](pr/light-campus.jpg)

**LIGHTING** sets light, shadows, reflections and surfaces: LOW is the old
look, MEDIUM the default, HIGH and ULTRA are for strong cards. If the game runs
too slowly it goes down a step and says so, and comes back at the start of a map
when there is plenty of room; LOWER IF SLOW turns that off.
`cargo run --release -- --benchmark` measures every step on your machine in
about a minute and writes `benchmark.txt`. The website keeps the old look.
[More on the light](LIGHT.md).

**VSYNC** (ON by default) shows each frame with a refresh of the screen: no
tearing, less heat, and never more frames than the screen has. OFF shows what
your computer can really do, up to MAX FPS, and may tear. It works at once.
Under Wayland the desktop may hold the screen's rate anyway, mainly in full
screen with NVIDIA drivers before 545. On the website the browser decides.
[Picture](pr/vsync.jpg).

OPTIONS > PICTURE has presets and separate rows, so you can trade looks for frame
rate one thing at a time. The nature rows are:

- **TREES** (LOW to ULTRA): detail and distance of trees and bushes.
- **GRASS** (OFF to ULTRA): how much grass is drawn, and how far out.
- **WATER** (LOW to HIGH): waves, reflections and shoreline foam.

Water is not solid: a drone that goes in is lost, and you start again from the
last gate or the pad.

## Explosions

OPTIONS > WORLD sets how a Kamikaze explosion looks and sounds. The
panel beside the rows plays the current choice.

![All explosion types](explosions.jpg)

| Type | |
|---|---|
| CLASSIC | what the game always had, and the default |
| MUSHROOM CLOUD | a tall stem with a rolling cap, stays longest |
| FIREBALL | a boiling ball of fire, black smoke, small flames left on the ground |
| SHOCKWAVE | a clear shell and a wall of dust race outwards, no fire |
| CLUSTER | a small burst, then fourteen more around it |
| FIREWORKS | coloured stars, then three rockets that burst above |
| PLASMA | a cyan and violet ball with crawling bolts |
| CONFETTI | a party popper: paper flutters down with the wind and lies there a while |
| BLOCKY | cubes that change size and colour in steps |

- **EXPLOSION TYPE**: one of these, or RANDOM for another one each time.
- **EXPLOSION SIZE** (SMALL to HUGE): only the picture and the sound. Blast
  radius, crater, damage and score are the same for every type and size. With
  others on the map it is drawn at most a little larger than normal.
- In multiplayer everybody sees the type and size its pilot chose; aircraft
  shot down in a Dogfight go off in your own type, always small.
- **EXPLOSION PARTICLES** (LOW to ULTRA), in OPTIONS > PICTURE: fewer are
  faster. The presets there set it too.
- **REDUCED FLASHES**, in OPTIONS > SCREEN & TEXT: light swells instead of flashing. Even without it there
  are never more than three flashes a second.

The types live in `src/boom.rs`. Nothing passes 6000 particles or lets smoke
cover the picture more than 17 times (ULTRA; 3500 and 11 on HIGH). What each
type costs:
`cargo test --release cost_table -- --ignored --nocapture`.

## Map editor and custom games

![The map editor](pr/editor.jpg)

CREATE > MAP EDITOR > NEW MAP: choose a landscape, click gates onto the
ground, put buildings, containers, ramps, trees and vehicles around them, press
F5 to fly it and Esc to go on building. Everything can be undone, the map saves
itself. GAME sets race or freestyle, laps, time of day, wind and drone.

SOLO > CUSTOM GAMES flies them, with records and a ghost of their own. EXPORT AS
A FILE writes a `.bosco` file to pass on, COPY SHARE CODE a text for a chat; open
one with OPEN A .BOSCO FILE or drop it on the window. It works the same on the
desktop and in the browser. On phones custom maps can be flown, not built.
The first track in 6 steps, keys, file format, limits:
[docs/CUSTOM_MAPS.md](CUSTOM_MAPS.md).
