# Development history

Notes from the first weeks of the game, kept as they were written. Much has changed since.
Back to the [README](../README.md).

## Development notes

From the first days of the game, newest first. Much has changed since; what came later is in the rounds below and in `docs/`.

- Analog VTX rework (user report): the glitch overlay was one thin rolling
  line; it is now a real 5.8 GHz analogue look - per-frame grain that
  thickens as the link degrades, a haze wash that lifts the blacks, rainbow
  fringed horizontal tear bands and a rolling sync stripe, plus momentary
  dropouts. Signal falls with distance from the pad, so the picture degrades
  towards the far end of the course and snaps back on the way home.
- Flight feel pass: static thrust-to-weight 2.8:1 -> 3.8:1 (WOT punch ~2.2 g
  net instead of ~1.5 g, hover still ~64% throttle), the pitch stall cue
  rebalanced so inverted flight holds like a real rate-mode quad, and ground
  friction made frame-rate independent so the landing slide is the same on
  60 Hz and 144 Hz screens. Probe tests pin all three.
- Terrain realism (PR #165): every map heightfield now sums three value-noise octaves (167/71/33 m) on top of the old sine base, steep faces blend the ground tint into the cliff rock colour using the baked normals, and a per-vertex speckle breaks up the flat floor tint. Maps stopped reading as one big sine wave under a flat colour.
- Trick naming (issue #95): full rotations are tracked as world-frame
  quaternion deltas (Drone::euler clamps pitch to +-90 deg, so euler
  samples cannot see a loop past halfway). 360 about pitch names
  BACKFLIP/FRONTFLIP by sign, about roll AILERON ROLL, about yaw HATY;
  the name flashes at completion, the trick adds to the trick score, and
  a clean touchdown banks a 0.5 style bonus. BOSCO_TRICK=1 ramps pitch
  for headless verification.
- Rebindable flight keys (issue #124): pitch/roll/yaw/throttle (both
  directions) and pause can be rebound from a KEY BINDINGS row in OPTIONS -
  the row opens a capture list of all nine bindings, ENTER starts capture of
  the selected row and the next key pressed is stored, ESC cancels. Bindings
  persist in options.json as a `keys` block (per-field serde defaults, so a
  partial object cannot reset the others; migrate_opts fills it from factory
  defaults on pre-#124 files). Flight decodes the bound keys per frame and
  pause honours the rebound key alongside Escape. PR #162.
- Sun glare (issue #81): when the view vector aligns with the palette sun,
  a radial halo is drawn at the sun's projected screen position plus ghost
  dots along the sun-to-centre line; unlit and additive, sized by FOV, faded
  off-axis, dimmed to a moon glare at night.
- Drifting cloud billboards (issue #80): a sparse layer of soft, unlit,
  alpha-blended billboards at altitude that drift with the WIND preset
  direction, wrap around the camera (parallax) and fade out between the
  camera and the sun. The puff texture is generated procedurally at boot;
  no new asset files.
- Per-gate splits vs the course target profile (issue #93): the finish
  screen now carries a SPLITS VS TARGET table next to the vs-best duel.
  Each gate's target time is derived from the gate geometry (cumulative
  straight-line distance at a 20 m/s racing pace), so the profile is pure
  geometry and even a first run gets per-gate green/red feedback.
- options.json schema migration (issue #123): an older-schema options
  file no longer silently loses every setting - load_opts fills the
  missing keys from one defaults table (opts_defaults), logs which keys
  were migrated, bumps the file to schema v2 and writes it back. Fresh
  boot defaults read from the same table, so the two cannot drift.
- Pause overlay OPTIONS row (issue #104): the pause screen now carries a
  real OPTIONS row - clicking it or pressing O opens the OPTIONS tab with
  the pause held; ESC back out of the menu lands on the pause overlay
  again. Options were main-menu-only before.
- Pitch-axis stall (issue #91): acro pitch rate now carries a stall term -
  past roughly 70 deg of nose-up the airspeed feel bleeds off (authority
  bled, nose drops with the stick centred) unless the pilot keeps feeding
  pitch, so loops have to be flown, not spun. Level flight is unchanged.
- Race/freestyle map split: the FREESTYLE row and SELECT MAP now open
  two separate map lists (FREE_WORLDS = the four spot maps plus the
  real-location worlds; everything else races). Picking a freestyle world
  flies straight into a freestyle session; race entry points (QUICK RACE,
  RANKED, row defaults) stay on the racing side.
- Fjordland: new freestyle-only map. Sea slab around the island (deep
  pits flood into inlets), steep dark-rock fjord walls, green grass,
  shore-side boathouse and boats; listed on the freestyle side only.
- Ground collision follows the heightfield: the ground-contact and
  ground-effect code used to clamp terrain height at 0.0, so pits, ravines
  and valley floors had an invisible floor at spawn height. All four
  sites now use the raw heightfield height (PR #146).
- Freestyle is timer- and DQ-free: the 3-2-1 countdown, the race-clock hold
  and the box around the map only apply to racing sessions.
  Freestyle restarts (R, auto-restart, post-DQ) go live immediately and
  flying anywhere over the open terrain is legal (PR #148).
- Music ducking (issue #116): the music bed dips ~6 dB for 1.5 s after a
  crash or the finish flag so the one-shot stack and the finish sting read
  clearly, then ramps back up over 0.35 s (0.08 s attack). Triggered at
  the crash-stack and the finish-transition sites; PR #130.
- Impact panning (issue #115): the crash stack now localises - the thud,
  crash and camera-break one-shots load as five pre-panned stereo variants
  each (L80/L40/C/R40/R80, equal-power), generated offline, and the game picks the slot by the hit normal
  projected on the drone's right axis. macroquad has no pan parameter, so
  the variants are the only way; a missing set falls back to the synth
  hit as before. PR #132.
- Gate chime pitch by combo streak (issue #118): chaining gates without a
  crash raises the gate blip's pitch - base for streaks 0-1, +2 semitones
  for 2-3, +4 semitones from 4 up - via three pre-generated pitch variants
  resampled offline from the base blip (macroquad has no pitch API, same
  trick as the #115 pan variants). A crash, a restart or the finish resets
  the streak; a missing raised slot falls back to the base blip. PR #134.
- UI click variation (issue #117): hover and confirm no longer repeat one
  identical sample - two more short synth variants (ui_click_b/c.wav, 44.1
  kHz mono, sine-envelope blips at different partials) join each event's
  pool and a small clock-seeded LCG picks a slot uniformly at random per
  event; `ui_hover` and `ui_click` stay in the pools. PR #136.
- Start (#23): `on_pad` pins the drone to the pad until GO, and the clock runs
  from GO (see [The clock](PLAYING.md#the-clock)). Gate 0 is the first gate to fly through. Course
  lines now start at x 0 so the start gate sits straight ahead of the spawn on
  every world. `BOSCO_COUNT0=1` skips the hold for headless shots. PR #53.
- Freestyle + real menu rows: every world's course list leads with
  FREESTYLE (free flight, no gates/countdown, trick score from attitude
  change, 0-gate finish guard); SOLO tab gained FREESTYLE; RANKED is the
  ghost-duel label; HOME/MULTI
  info screens and a JOIN SESSION ghost-duel list replaced rows that only
  launched races; CREATION tab is a track editor (gate shapes, target time,
  test fly) persisted to custom_course.json. PR #47.
- INVERT PITCH is on by default and flips the AIRFRAME response only: the
  stick overlay keeps drawing the physical stick direction, so the overlay
  never shows a stick moving opposite to the hands.
- Round-16 playtest residuals, three fixes: (a) the calibration bar panels
  now rewire mis-wired sticks - per-axis travel from rest (`cal_act`) is
  tracked and if either of a panel's default axes stays silent the panel
  pair is replaced by the most active axes of the same candidate pool
  (gamepad left {0,1,4,5}, right {2,3,6,7}; radio {0..3}), so a pad whose
  right stick sits on unexpected axes calibrates and flies correctly;
  (b) the propeller loop mix went noise-forward (hiss 0.55→0.80, blade-pass
  tones 0.34→0.16, AM depth 0.15→0.06) because the tonal partials were the
  "ringing" heard whenever the throttle moved; (c) `BOSCO_DBGAXES=1` prints
  raw + normalised stick readings once a second so a misbehaving pad can be
  reported with exact numbers. Verified: headless render byte-identical to
  the round-15 shot (no pad in the sandbox, so the default pair path).
- Drawcall capacity (the long-standing "heightfield invisible from above"
  bug): macroquad clamps every `geometry()` call to `draw_call_vertex_capacity`
  (default 10000) and `draw_call_index_capacity` (default 5000) and only warns
  on the clamp (vendor-mq/src/quad_gl.rs geometry()). The 25921-vertex /
  283056-index terrain silently lost everything past index 5000. `conf()` now
  sets 65536 / 524288. Any future big mesh needs this in mind.
- OPTIONS tab is now live: seven cycle-able rows (AUDIO VOLUME, EXPO, RATE
  PROFILE, WIND, STICKS OVERLAY, INVERT PITCH, FIELD OF VIEW). A/D or click
  cycles the selected row, W/S picks, Tab switches tabs. Rates/wind share
  state with the in-flight X/B keys; volume scales every play_sound call and
  the motor bank; expo feeds shape(); FOV feeds the FPV camera.
- Acro rotation no longer clamped to +-180 deg on pitch/roll (the old clamp
  made loops stop mid-flip); rates integrate through sin/cos so pitch, roll
  and yaw all spin forever like a real gyro.
- Control-sign audit: the flight/camera model is self-consistent (+roll =
  bank right, +pitch = nose up, +yaw = turn LEFT because fwd = -(sin,cos)
  yaw), so only the yaw key/pad wiring was backwards vs. player expectation;
  yaw is now negated at the input stage (keys and gamepad), roll/pitch left
  alone. The demo autopilot sets stick values directly in the body frame and
  is unaffected. Keyboard axes are scaled by KBD_SENS = 0.3 because binary
  keys at rate-profile speeds are uncontrollable; gamepads keep full rate.
  Motor bank fades in over ~0.3 s on arm (motor_fade) so spool is not a click.
- Background music stand-in: 12 s synthesized ambient pad loop (Am-F-C-G,
  chords crossfaded, all partials whole-cycle-quantized so the loop closes
  seamlessly - same trick as the motor wavs). Looped at volume 0 at boot and
  raised per frame to 0.22 * master; the OPTIONS tab gained a MUSIC ON/OFF
  row (index 7). The idle motor hum base was dropped 0.2 -> 0.12 of thr so
  spool idle stops dominating the mix before you fly.
- Audio diagnostics: every one-shot sound now logs ("snd: countdown N",
  "snd: GO", "snd: motors arm"; gate blips already log "gate N t=") so an
  unexpected beep/hum report can be pinned to a source from game.log.
- Spawn beep fix: the gate-crossing test flips on `prev[i] <= 0.0 && s > 0.0`,
  and prev defaulted to 0.0, so frame one of every race read as "crossed" and
  fired a false gate chime - audible right when the first throttle input
  lands. prev is now seeded with the true signed side of each gate when the
  race starts. The gate blip itself was also replaced: soft two-tone chime
  (1318.5/1760 Hz) under a raised-cosine envelope. WAV lesson while doing it:
  the RIFF byte-rate field must be sample_rate * block_align (22050*2 = 44100
  for mono-16-bit); writing 22050 there makes audrey fail with
  UnsupportedFormat and the game panics at load, before any frame renders.
- Sound jitter + controller fixes (playtest round 3):
  * the menu hover blip (ui_swap) fired on every row boundary crossed, so
    sweeping the mouse machine-gunned it - it is now rate-limited to one blip
    per 0.25 s (hover_cd);
  * the motor bank's crossfade weights react to per-frame dt and rpm noise,
    which audibly jittered the spool - each bin's volume now low-passes at
    ~25 Hz (motor_vol_sm) before set_sound_volume;
  * gamepad: the js thread only ever opened /dev/input/js0 and divided raw
    axis units by 32767, so a pad on js1 or one whose joydev range tops out
    at 255/1024 read as dead. It now scans js0..js3, logs which node it
    listens on, auto-calibrates each axis to the largest deflection seen,
    and the Mode-2 signs are corrected: throttle = -stickY (stick up =
    throttle), pitch = -stickY (stick up = nose-up). Roll/yaw signs were
    already right.
- Calibration UX round 5: the sweeps now show a controller glyph - two stick
  circles with live dots (gamepad: L=axes 0/1, R=2/3; radio Mode 2: R=0/1,
  L=2/3) plus trigger slots - so it is visible which stick moves which axis,
  and a per-axis coverage checklist (travel from the sweep-start rest point
  relative to the group's largest travel) showing what is left to cover; a
  step auto-advances once every axis in it is >=95% covered, or ENTER skips.
  BOSCO_CALPH / BOSCO_CALKIND env hooks jump into a phase for headless shots.
- Mouse: the hardware cursor was reported invisible on some setups, so the
  game hides it (show_mouse(false) at boot) and draws its own white arrow at
  mouse_position() on every screen the mouse is used on (menu, calibration,
  pause). Click/hover logic is unchanged — it never needed the OS cursor.
- CONNECT CONTROLLER screen now lists detected input devices (/dev/input/js0-3
  with their /sys/class/input/jsN/name labels) and takes the pick: W/S
  device, A/D type, ENTER connects. The js thread reads and merges EVERY
  live js node at once (see round 9), so the pick is only a preference.
- Round 9 (controller "works in the main game, not here"): the js reader
  used to open ONE node and block on it, so a pad whose events arrive on a
  different node, or plugged in after boot, was ignored. gamepad_thread()
  now uses poll() over every open /dev/input/js0..3 (200 ms timeout),
  drains all readable fds, and merges axis events from ALL nodes
  into PAD_RAW - selection is a preference, not a gate. A 500 ms rescan
  opens newly plugged nodes and drops unplugged ones (POLLHUP/POLLERR), so
  hotplug works. A connected pad with no events yet still reads as "move the
  sticks - no input yet".
- Round 9 calibration: the sweep time limit is gone. Each stick step ends
  on full coverage OR a DONE button (bottom-right, clickable) / ENTER - no
  countdown. cal_timer was removed entirely; the sweep draws the DONE button
  in place of the old "{n}s" text.
- Round 10 ("pressing A goes up, pressing B goes right"): the js reader
  filtered events on `typ == 1`, but per the kernel uapi (joystick.h)
  JS_EVENT_BUTTON=0x01 and JS_EVENT_AXIS=0x02 - so face BUTTONS were stored
  as axes and the sticks (typ==2) were never read at all. Fixed to
  `typ & 0x7f == 2` (0x80 = initial-state flag, accepted on open). This bug
  was present since the first js-reader implementation and explains every
  earlier "controller doesn't work" report. Also: norm_axis() now ignores a
  saved calibration whose axis span is <= 1 raw unit (button-era garbage)
  and falls back to the live PAD_MAX scaling instead of clamping to +-1.
- Round 11 ("add a way to recalibrate" + bad-manufacturing pre-check):
  the OPTIONS row is now labelled RECALIBRATE and BACKSPACE steps back one
  phase on any calibration screen. New phase 2 "AXIS CHECK - UP THEN RIGHT"
  runs before the corner sweep: sequential UP / RIGHT prompts per stick
  watch which physical axis actually moves and its sign, so pads with
  swapped or flipped axes are caught before corners are walked. The save
  folds the result into PadCal.sgn (per-axis sign, makes up/right read +1)
  and swaps the two map entries when the UP/RIGHT prompts hit the wrong
  pair; slots fed by a stick that never answered the check keep the old
  invert defaults. Phases renumbered: 1 connect, 2 check, 3/4 corners,
  5 mapping; BOSCO_CALPH clamps to 5.
- Round 12 ("not recording all axes / inaccurate calibration / thrown into
  a race when calibration ends"):
  * the frame calibration ends no longer leaks its ENTER/click into the
    menu input (menu block also requires the frame not to have started
    inside calibration), so saving calibration stays in the menu instead
    of launching QUICK RACE.
  * every axis is min/max-recorded for the whole walk (phases 2-5), not
    only the corner-sweep phases, and a new phase 5 "MOVE EVERY OTHER
    CONTROL" walks triggers / d-pad / sliders with a span bar per axis.
  * the js thread asks the kernel for each axis' true range with ioctl
    EVIOCGABS at open (PAD_RANGE), so controls that emit nothing at rest
    (triggers) are known to exist, show in the axis list, are required by
    the walk, and save with the kernel range when never walked. Phases
    are now 1 connect, 2 check, 3/4 corners, 5 other controls, 6 mapping;
    BOSCO_CALPH clamps to 6; BOSCO_CALHOLD=1 pins phase 5 for screenshots.
  * sweep coverage is per-axis (deviation vs that axis' largest-ever /
    kernel-reported deflection) instead of relative to the stick's
    dominant axis, so pads with unequal stick ranges can reach the 95%
    green on both axes; the draw block uses the same formula.
- Round 13 ("left stick up measures up and left, right stick up does
  nothing"): the axis check watches ALL 8 axes instead of only the
  default-map pair for the stick being prompted, so pads whose sticks
  live on unusual js axes (right stick dead-axed) are still detected.
  Each detection records which axis moved: UP teaches that stick's
  vertical axis, RIGHT its horizontal one (stick_ax). The corner sweeps,
  their coverage bars and the mapping defaults then follow the discovered
  axes (right stick v/h = pitch/roll, left stick v/h = throttle/yaw),
  falling back to the old kind-based pairs when a stick was never
  checked. stick_ax resets wherever the chk state resets (BACKSPACE,
  connect, RECALIBRATE).
- Round 14 ("one move goes through all of them"): the check auto-advanced
  whenever the held stick satisfied the next prompt, so a single movement
  burned all four. Each prompt now ends only on its own DONE button (or
  ENTER); detection just records the axis live ("DETECTED axis N +/-").
  A step only trusts movement that starts from rest (chk_armed: all-axis
  deviation under 30% of the threshold re-arms it), so a stick held over
  from the previous prompt cannot record the wrong axis.
- Round 19 (startup hang, Arch/Wayland, real gamepad): no window ever
  appeared because the first frame self-deadlocked on the `CAL` mutex.
  In `sticks()` the channel closure ran
  `CAL.lock().unwrap().as_ref().map(..).unwrap_or_else(|| chan_axes(pad_kind()))`;
  the guard lives to the end of that expression, and with no
  controller.json yet (CAL = None) `unwrap_or_else` called `pad_kind()`,
  which locks CAL again. std Mutex is not re-entrant, so the main thread
  blocked forever before the first present (XWayland only maps a window
  once a frame is committed). It needs a live pad (PAD_RAW = Some), which
  is why headless/Xvfb never reproduced it. All CAL reads now go through
  `cal_now()` (copy, guard dropped immediately) and PAD_RAW is copied out
  before the stick block. Regression test:
  `pad_lock_tests::sticks_with_pad_and_no_calibration_does_not_deadlock`
  (times out at 3 s on the old code).
- Dust devils (issue #112): two or three rotating, tapering columns of
  stacked alpha quads wander the far desert floor, drifting with the WIND
  preset and wrapping inside the basin. The visibility law took two rounds
  of headless screenshots to get right: a `BOSCO_DUSTPROBE=1` red column at
  80 m bisects the billboard pipeline from the fade law, the anchor band
  sits at 200-500 m with 14-34 m quads, and the near fade is
  `(dist-60)/120` so the band renders at full alpha. PR #169.

## Round 23 - ghost replay persisted (issue #6)

- `Ghost { course, time, s: Vec<[t, px,py,pz, qx,qy,qz,qw]> }`, one sample
  per `GHOST_DT` (1/30 s) of race time, so the replay does not depend on
  the frame rate the run was flown at. `Ghost::at(t)` lerps position and
  slerps attitude between the bracketing samples; a recorded sample
  replays bit-exact.
- A new best time writes `ghost_<World>_<Course>.json` next to
  controller.json/options.json (cwd first, then the exe dir, via
  `data_paths`). It is loaded at boot and on every course switch, so BEST
  and the ghost survive a restart. `ghost_*.json` is git-ignored.
  BOSCO_WARP runs never write a file.
- The ghost is a translucent cyan quad (body, arms, motor pods, prop
  discs, alpha 0.55/0.35) oriented with the recorded attitude.
- `ghost_tests::ghost_replay_is_deterministic_over_60s`: 60 s of scripted
  flight at 120 Hz, recorded like the main loop; a second run produces the
  identical ghost, the JSON round trip is lossless, every sample replays
  exactly and every live frame replays within 5 cm / 1 deg.
- Headless check: a 86.76 s demo run saved 1949 samples; the next boot
  logged `ghost: loaded`, showed BEST 86.76, and the cyan ghost flew ahead
  through gate 4.

## Round 24 - ground texture tiling and filtering (issue #7)

- Bug: miniquad creates every texture with ClampToEdge, and the terrain
  and cliff UVs run far outside 0..1. So the ground was only ever textured
  inside the first 65 m repeat at x, z >= 0; everywhere else the sampler
  smeared edge texels into long streaks (and x < 0 was a single clamped
  column). `set_repeat` gives the tiled ground and cliff textures Repeat
  wrapping; the gate atlases stay clamped.
- Bug: the ground PNGs carry the BC3 alpha block (a mask, mean ~50%), so
  the ground was drawn half transparent and the sky colour showed through
  as blue streaks. `load_ground_texture` forces alpha to 255 at load
  (the PNGs on disk are unchanged).
- Bug: the 21 per-world ground textures in `ground_lib` never got a mip
  chain (only the old fixed textures went through
  `set_trilinear_mipmaps`), so every world's ground aliased into streaks
  and blue/grey moire at range. They now get trilinear mips.
- Trilinear alone smears a finely tiled ground to its average colour a
  few metres ahead of a low FPV camera, so `set_anisotropy(t, 8)` adds 8x
  anisotropic filtering (GL_EXT_texture_filter_anisotropic, raw GL from
  main.rs; vendor-mq untouched; the previous texture binding is restored
  so miniquad's binding cache stays valid; no-op if the driver lacks it).
- `ground_tile_m(world)` replaces the flat `x / 65` UV with a per-world
  repeat size in metres. The table is set from the physical size of what each texture shows
  (512 px per repeat, texels/m = 512 / tile):

  | world | tile (m) | texels/m | texture shows |
  |---|---|---|---|
  | DriftYard | 8 | 64 | asphalt, concrete slabs |
  | the meadow of the mini games | 65 | 8 | foliage atlas, wrong texture (unchanged) |
  | fallback grass/snow | 8 | 32 (256 px) | |

- Before/after sheet (Alpine, Paris, Forges, on the pad and in flight):
  grass, asphalt and cobbles now read at their real scale instead of
  streaks.

## Round 25 - sun shading, shadow, sky, haze (issues #13, #15)

- `Palette` gained `sun` (unit vector to the sun), `sun_col`, `haze` and
  `fog` (start, full). One field set per world, used by both the shading
  and the sky. Sun elevation by biome (desert 62 deg, WinterMood 22 deg,
  alpine 40, city 46, stadium 52, industrial 36, rural 38); azimuth from
  the world seed, so each world is lit from its own side.
- Terrain: per-vertex normals from central differences of the height
  grid; Lambert + 0.42 ambient baked into the ground and cliff vertex
  colours, normalised so flat ground keeps its old (hand-tuned) brightness.
  Slopes facing away from the sun are darker and the basin reads with form.
  Gate planks (`bar3d`) get two-sided Lambert against the world sun.
- Blob shadow: a 14-segment soft disc under the drone, each vertex on the
  terrain it covers, radius 0.22 m + 3% of height, alpha 0.5 fading to 0
  at 25 m above ground.
- Sky: a gradient dome (radius 4.5 km, inside the 10 km far plane) around
  the camera: haze at the horizon to the palette sky at 30 deg to a deeper
  zenith, haze below the horizon. Sun disc + wide soft glow billboard at
  `pal.sun`. `BOSCO_LOOKSUN=1` aims the camera at the sun for checks.
- Distance fog: a world material (default 3D shader + per-fragment fog
  toward `pal.haze` by distance from the camera, smoothstep between the
  fog range, max 92%). All world geometry draws with it; the HUD goes
  back to the default material. Fog lives in the shader because vertex
  colours clamp at 1.0; the haze colour is <= 1.0 so nothing clips.

## Round 26 - quad airframe with spinning props (issue #17)

- `build_quad_mesh()`: one body-space mesh built at boot (bottom + top
  carbon plates, stack, orange battery, camera pod at the nose, four X
  arms, four motor cans with orange bells), fixed per-face shading.
  QUAD_ARM 0.11 m (220 mm motor-to-motor), PROP_R 0.0635 m (5").
- `build_props(spin, rpm/RPM_FULL)`: two crossed blades per motor,
  alternating spin direction; from 20% to 40% rpm the blades fade and a
  translucent disc fades in (motion blur). Rebuilt per frame (~200 verts).
- Both draw under `push_model_matrix(rot, pos)`: one instance, model
  matrix only. Chase cam shows it; FPV hides it as before.

## Round 27 - gate and terrain collisions, crash + respawn (issue #14)

(The respawn below is AFTER A CRASH: QUICK today, see [After a crash](PLAYING.md#after-a-crash).
Gates stop nobody any more, see [The clock](PLAYING.md#the-clock); the ground does.)

- `Gate::bars()` gives the solid frame as segments, matching what is
  drawn: two posts + top bar (or the triangle's three sides) plus the
  support legs. The drone (radius 0.17 m, prop tips) collides with them
  as capsules (bar radius 0.1 m): pushed out along the contact normal,
  velocity into the bar removed with a 0.3 bounce, the gate flashes, and a
  synthesized thud plays.
- Hits faster than 7 m/s into a bar, or 5 m/s into the terrain (along
  `Terrain::normal`), crash: motors cut, the airframe tumbles about the
  impact axis, a synthesized crunch plays, and after 1.5 s the drone
  respawns 2.5 m past the last passed gate (or on the pad), level and
  facing down the course, with +2 s on the race clock. No gate scores
  while crashed or on the respawn frame. Softer ground contact still lands.
- Collision only runs inside `Drone::update`, so it is paused with the sim.
- Tests: `collision_tests` (3 m/s bump bounces without passing through;
  15 m/s hit crashes and respawns at the last gate with the penalty; a
  12 m/s nose dive crashes, a 2 m/s touchdown lands). The ghost test now
  flies a scripted altitude hold in angle mode with no gates, so it stays
  airborne for the whole minute instead of sliding on the ground.
- The demo autopilot still flies all 26 gates with no crash
  (86.8 s).

## Round 28 - course minimap (issue #16)

- `draw_minimap`: 180 px panel, bottom-right. North-up (screen up = -z).
  Polyline from the start pad through every gate of the live gate list,
  flown legs green and the rest grey; passed gates as solid dots, the next
  gate a yellow dot, the finish a small checker, the start a green square.
  The drone is an orange heading arrow (nose direction projected on the
  ground). The fit (uniform scale, 12 px margin) is recomputed from the
  gates every frame, so a course change rescales it.
- Hidden while a menu or calibration screen is up.
- OPTIONS row 10 MINIMAP ON/OFF (RECALIBRATE moves to row 11), persisted in
  options.json; files written before this load with the minimap on
  (`#[serde(default)]`, covered by a test).

## Round 29 - wind layer (issue #5, item 3 only)

- `make_wind()`: a 6 s seamless loop of low gusty air noise (two
  lowpasses band it to ~60-700 Hz; 0.5/1.5 Hz gust swell in whole cycles;
  filters run twice over the periodic noise, so the seam does not click).
  Fully synthesized.
- Started with the prop loop on arming, looped at volume 0. Volume is
  `0.5 * wind_gain(airspeed)`, where airspeed = drone velocity minus the
  wind preset's air movement and `wind_gain` is a smoothstep from 2 to
  32 m/s. Smoothed at ~6 Hz, ducked by the ESC pause, scaled by AUDIO
  VOLUME. The prop loop and its arm/spool behaviour are unchanged.
- Test: the WAV header byte-rate = sample_rate * block_align, the loop is
  >= 4 s, the seam step is no bigger than a normal sample step, and the
  gain curve endpoints hold.

## Round 30 - crash feedback (issues #27, #28)

- Builds on the round 27 collisions (#14). `Drone` records `crash_v`
  (impact speed) and `crashes` (per run; R or a new race resets it).
- On a crash: the motors cut to 0 rpm, so the props visibly spin down and
  the motor sound follows them down; after the respawn they spool up from
  zero. Camera shake (three incommensurate sines on position and target,
  amplitude from the impact, decaying ~5/s) in both cameras. Red screen-
  edge vignette fading over ~1 s, plus a brief full-frame tint on hard
  hits. "CRASHED  NN km/h" in red while down, and "CRASHES n" under the
  HUD's GATES/TIME block. Gate bumps give a small shake and flash.
- `BOSCO_CRASH_AT=<tick>[,<m/s>]` slams the drone into the ground for headless
  checks: the shot shows the red vignette, CRASHED 49 km/h, CRASHES 1 and
  the tumbling quad.
- Not done: controller rumble (Linux joydev has no force feedback; that
  needs evdev FF and is issue #43).

## Round 31 - wind gusts (issue #36) and a real battery (issue #39)

- Gusts: `gust_accel(t, wind_preset_mult, exposure, agl)` is slow noise from
  incommensurate sines: bursts along the wind direction (up to ~2.2 m/s^2
  at full exposure) plus a smaller lateral sway, scaled by the WIND preset
  (OFF = none), the world's `gust_exposure` (alpine 1.3, desert 1.15,
  industrial/rural 1.0, stadium 0.6, city 0.45) and height above ground
  (sheltered near the floor, full by ~25 m). The main loop sets
  `drone.gust` each frame and `Drone::update` integrates it; tests leave it
  at zero. Gusts also feed the wind audio layer (round 29). No foliage
  sway yet: there is no foliage to sway (#31).
- Battery: pack current is now 45 A x (rpm fraction)^1.5 + 0.25 A per m/s
  of airspeed (was rpm^2 only). The OSD BAT line shows percent plus
  minutes left at the smoothed current draw ("BAT 90%  3:26"). Under 10%
  it blinks red with a LOW BATTERY banner; at 0% the motors cut (target
  rpm 0), the quad drops and lands or crashes (the round 27 ground rule),
  and the banner reads BATTERY EMPTY.
- Demo: still finishes all 26 gates, but in 117.8 s instead
  of 86.8 s. The autopilot does not correct for gusts and sometimes
  grinds along a post before it gets through.
- Tests: gusts are zero with WIND off, a ridge gusts >2x a street, gusts
  are weaker near the ground and stay under 6 m/s^2; an empty pack cuts
  the motors at full stick and the quad comes down; draw grows with
  throttle.
- `AUDIO_LEVELS` has six steps down to 10% (default 80%); every sound is
  normalized by its RMS, not its peak.

## Round 32 - finish sequence (issue #37) and ghost duel splits (issue #42)

- Finish: for the first 3 s the camera breaks to a slow orbit around the
  drone (4 m out, rising), then the race view returns behind the card.
  The old scattered FINISH / MEDAL / NEW RECORD texts are one centred
  results card: TIME, GATES n/N, BEST (the best before this run, or
  "first run"), DELTA vs that best (green ahead, red behind), MEDAL, NEW
  RECORD, and "R retry · Q menu". Q on the card opens the menu. The medal
  ladder on the right stays. The auto-restart waits 6 s instead of 4 s,
  so the card can be read. The gate popup is hidden once the card is up.
- Ghost duel: `Ghost.splits` holds the race time at every gate pass
  (`#[serde(default)]`, so older ghost files load with none). During a
  run, each gate pass compares with the best run's split at that gate:
  "DELTA +0.42" plus a small +-2 s bar under the HUD time block, and the
  gate popup gets the delta too. After the finish, a SPLITS VS BEST panel
  lists every gate's delta (13 per column) when a best existed.
- Test: an old ghost JSON without splits loads, and splits round-trip.

## Round 33: per-world obstacles (#29, #31, #32)

- Extends Timothy's `build_obstacles` layer instead of rewriting it. `Obstacle` keeps `{p, r, tree, flash}` and gains `sp: Species` (Broadleaf, Pine, Palm, DeadTree, Boulder, Barrier, Crate). Destructibles (#30, #41) can add `hp` on top.
- `obstacle_profile(world, kind)` sets density, tree share, species lists and the race-line clearance per world family: Alpine/WinterMood dense pines (620 tries, 70 % trees), Rural mixed broadleaf/pine, Desert sparse palms, dead trees and sandstone boulders, City and Stadium concrete jersey barriers and crates with the odd park tree, Industrial dead trees, crates, barriers and boulders, QuarryValley mostly boulders.
- Collision height comes from `Species::height_k` via `Obstacle::top()`; the push-out + velocity kill + flash contract is unchanged.
- `draw_obstacle` draws each species as a draw_cube stack. Boulders take the world cliff colour, snow worlds get frosted canopies and snow-tipped pines.
- Test `every_world_scatters_its_own_species_off_the_race_line` checks species per world, the clear corridor, collision tops and a stable layout across rebuilds.

## Round 34: destructible obstacles (#30)

- `Obstacle` gains `hp`, `fall` and `fall_dir` on top of `{p, r, tree, flash, sp}`. `Species::hp(r)`: crates 6, dead trees 8, palms 14, pines and broadleaf trees under r 2.4 take 18 (m/s of impact speed). Boulders, jersey barriers and big trees never break.
- Collision moved into `Obstacle::collide`. Below 3 m/s nothing takes damage. A hit that uses up the hp breaks the obstacle: the drone smashes through keeping 70 % of its speed instead of bouncing, and the obstacle stops colliding. Otherwise the #29 push-out + velocity kill + flash is unchanged.
- Broken trees topple about their base away from the drone over 0.7 s (ease-out to ~83 degrees). Crates are crushed flat. Drawn by pushing `Obstacle::fallen_model()` around `draw_obstacle`.
- Everything stands back up on every restart path (R, auto-restart after the results card, disqualification, race start).
- Test `breakables_snap_on_hard_hits_and_rock_never_does`.

## Round 36: frustum culling (#120)

- `Frustum::from_matrix(cam.matrix())` pulls the six clip planes out of the camera matrix every frame (Gribb/Hartmann, GL clip space). `sees(c, r)` rejects a bounding sphere only when it lies fully outside one plane.
- Landmarks are culled with their box half-diagonal. Obstacles are culled with a sphere around the whole stack (centre at half height, radius max(height, 3r)), so a toppled tree still fits. Collision is untouched because only drawing is skipped.
- Test `frustum_culls_only_what_is_fully_off_screen` (ahead, behind, far right, above, and a sphere straddling the edge).
## Round 35: OSD instruments (#100, #101, #103)

- Compass tape (#100): an amber caret marks the next gate's bearing. When the gate is outside the tape's +-62 degree window, an arrow pinned to that edge points toward it. `compass_deg(v)` uses the tape's convention (heading = -yaw, 0 = N).
- G meter (#101): `GMeter` takes proper acceleration (gravity included, so 1.0 when hovering and 0 in free fall) from the velocity history, smoothed over ~0.12 s. The peak holds for 2 s and then decays. Steps above 30 G are respawn teleports and are ignored. Shown as "G x.x  PK y.y" with a 0–6 G bar in the right column. Display only, with no gameplay effect.
- Pitch ladder (#103): the old +-30 degree ticks become a full +-90 range with bars every 10 degrees. Bars are numbered at both ends, solid above the horizon, dashed below, with end ticks pointing toward the horizon. Only bars within +-130 px of the centre are drawn. The ladder rolls with the horizon line.
- Tests `g_meter_reads_hover_freefall_and_turns` and `compass_bearing_matches_the_heading_tape`.
## Round 37: colour-blind safe gates (#125)

- OPTIONS row 13 COLOURBLIND (RECALIBRATE moves to row 14). Saved as `Opts.cb_gates` with `#[serde(default)]`, so old options.json files load with it off. BOSCO_CB=1 forces it on for headless shots.
- `gate_colors(i, next, n, cb)` returns (frame, corners). The default palette is unchanged: rainbow frames, a green next gate and yellow next corners. Colour-blind mode codes by brightness instead of hue: the next gate is orange with black corners, upcoming gates are white and gates already flown are dim grey. `next_marker_color` turns the next-gate diamond and edge arrow orange to match.
- Test `colourblind_gates_are_luminance_coded_and_old_options_load` checks the luminance steps, corner contrast, the unchanged default and an old options file.
## Round 38: ground-effect cushion (#88)

- `ground_effect(agl)`: below 2 m above the drawn terrain, thrust gets up to +12 % and a descent is damped by up to 2.5 /s. Both scale with (1 - h/2)^2 and are exactly zero from 2 m up, so cruising flight is unchanged. Climbing is never damped, only sinking.
- Applied inside `Drone::update` before integration, from the same terrain height the ground contact uses.
- A hard nose-in still crashes: a 12 m/s dive at 0.1 m loses about 4 % in the last frame. The existing crash test passes unchanged.
- Test `ground_effect_cushions_low_and_vanishes_high`: the curve values, plus an unpowered 2 m drop at 6 m/s that touches down slower than gravity alone would give (5–8 m/s).
- Demo autopilot run: gates in order with no crash.
## Round 39: motor-torque roll coupling (#87)

- `torque_kick`: every change of commanded yaw rate adds `TORQUE_K` = 0.18 rad/s of roll per rad/s of change, in the opposite direction (left yaw rolls right), and the kick decays at 5 /s (~0.2 s). It is driven by the commanded yaw rate (`yaw * RATE_YAW * rate[2]` in acro, the 220 deg/s angle-mode rate otherwise), so it follows the RATE profile.
- Acro adds it to the body roll rate. Angle mode adds it to the roll target step, and self-levelling then takes it back out.
- It follows the change in yaw, not the yaw rate itself, so a held yaw doesn't slowly drift the quad over. A real flight controller cancels the steady torque, and only the spin-up transient shows through.
- Test `yaw_input_kicks_a_small_opposite_roll_that_fades`: the peak is between 0.5 and 12 degrees in both modes, it fades under steady yaw, angle mode levels out, left yaw rolls the same way as a right-roll input, and it scales with the rate.
- Demo autopilot: gates in order with no crash.

## Round 40: tired pack + battery OSD (#89, #102)

- (Quads: now as under "Stick, motors and battery" below.) The pack voltage follows the load with a 0.35 s lag (`PACK_V_TAU`), so it dips on a punch and visibly recovers at idle. Thrust already scales with volts², so the sag is felt as well as shown.
- `low_battery_limits(soc)`: below 20 % charge, the rpm ceiling falls linearly to 55 % of the throttle range and spool-up gets up to 1.8x slower, so full throttle goes soft before the pack dies. An empty pack still cuts the motors (#39).
- OSD battery line: `BAT 23.1V 94%  3:25`, with pack volts from the sag model and time left at the 4 s averaged draw.
- Test `tired_pack_sags_recovers_and_softens_full_throttle`.

## Round 41: next-gate ground chevrons (#78)

- `gate_chevrons(gate, terrain, from)`: three V marks on the ground 4, 7 and 10 m before a gate, pointing through it along the direction of travel (+normal, the same side as the crossing test). They fade in from 150 m to 110 m.
- Drawn for the next three gates while racing. Each mark is two flat arms under a model matrix (gate heading, then ±0.65 rad per arm), in the next-gate marker colour, so colour-blind mode turns them orange too. Frustum-culled.
- Test `ground_chevrons_point_through_the_gate_and_fade_in`. Headless FPV shot confirms the marks point at the gate ahead.

## Round 42: windsocks and flags (#106)

- `windsock_spots`: a windsock 10 m beside every sixth gate (2, 8, 14, 20, ...). Flags go on top of the four tallest landmarks (over 8 m).
- `windsock_pose(wind_ms, t, phase)`: droop is 1.35 rad × (1 − ws/8), so a calm sock hangs and one from ~8 m/s stands level. Flutter amplitude (0.04 + 0.035·ws, capped at 0.4 rad) and frequency (1.5 + 0.6·ws Hz) both grow with the WIND preset (0.2 / 1 / 2 / 10 m/s).
- `draw_wind_marker` chains a model matrix down the segments: the downwind heading matches the sim's wind push, each segment adds its own flutter and a little extra droop. Socks are orange and white, flags red and white. Frustum-culled.
- Test `windsocks_read_the_wind_preset` checks droop and flutter ordering across presets, that the heading matches the sim's wind vector, and that socks are clear of the gate openings.

## Round 43: local top-5 leaderboard (#96)

- `Leaderboard { courses: BTreeMap<"World/Course", Vec<LbEntry { time, ctrl, date }>> }` keeps the best five per course. `insert` returns the new run's rank when it makes the board.
- Saved as leaderboard.json through `data_paths`, next to options.json and the ghost files, and gitignored like them. The issue asked for data/leaderboard.json, but data/ holds compiled-in game data, so runtime saves stay out of it.
- `ctrl` is PAD when a joystick is live, otherwise KBD. `date` is the UTC date from `ymd_from_days` (civil-from-days), so no date crate is needed. Warped test runs don't count.
- `draw_top5`: on the finish screen under the medal ladder (the new entry in green, "YOU MADE IT"), and in the menu's course list for the highlighted course.
- Test `leaderboard_keeps_the_best_five_in_order` covers ordering, the cap, ranks, a JSON round trip and dates. A headless full lap shows the run inserted at #3 on a seeded board.

## Round 44: far horizon silhouettes (#79)

- `build_horizon(pal)`: two closed ridge rings around the basin centre, at 1500 m (1.5x the 1 km world radius) and 2200 m. Each has 180 segments, both windings and 724 vertices, so it fits u16 indices. Ridge height (`horizon_ridge_h`) is a seeded sum of four sines, so each world has a stable skyline.
- Colours are the haze pulled toward the cliff tone, with the far ring paler. Rings are drawn right after the sky and sun and before the fog material, so fog doesn't wash them into the sky. Rebuilt only when the world or seed changes.
- Dead end: the first heights (90–250 m) sat entirely behind the basin's own cliff rim, about 6° from the centre, and never showed. A red-tinted debug pass confirmed it. The near ring now peaks at 260 ± 140 m and the far ring at 420 ± 200 m.
- Test `horizon_rings_are_closed_seeded_and_u16_safe`.

## Round 45: gate combo multiplier (#94)

- `Combo`: gates passed within `COMBO_WINDOW` (5 s) of each other chain. The multiplier is x1 for the first gate plus 0.25 per chained gate, up to x4, and each gate scores 100 × multiplier. A gap past the window, a crash or a restart breaks the chain. The score is kept for the run, a restart resets it, and the start trigger (gate 0) doesn't count.
- HUD (right column): `COMBO x1.75` with a draining window bar while a chain is live (2+ gates), then `SCORE n`. The finish screen adds `SCORE n  best x…` under the card.
- Uses the same gate-progress hook as the #118 streak chime, so it works wherever gates are scored (races and challenges).
- Test `combo_chains_inside_the_window_and_breaks_outside`.

## Round 46: crash marks (#45)

- `Decal { p, n, size, born, snow }` is placed on the ground under each crash: terrain height + 4 cm, tilted to the terrain normal, 1.2 m + 0.08 × impact speed (max 4 m).
- Scorch (dark rim + darker core) normally, or a disturbed-snow patch (pale blue-grey) in snow worlds. Each mark gets a per-spot twist and an offset second rim so they don't read as identical squares.
- Full opacity for 20 s, then a linear fade to nothing at 30 s. Session only: the newest 24 are kept and faded ones are dropped. Frustum-culled.
- Checked with a red/blue debug tint that the mark lands where the drone hit (BOSCO_CRASH_AT=150, shot at 162).
- Test `crash_marks_sit_on_the_ground_fade_and_cap`.

## Round 47: return-to-home (#92)

- Press H to start RTH, and press H again or move any stick past 0.25 to cancel. It won't start on the pad or while crashed, and a crash or the menu cancels it.
- `rth_step(phase, drone, home, ground_y, dt)` is a state machine: Climb to 25 m above the pad (or stay higher if already above), Cruise straight back at up to 14 m/s while yawing toward home, Hold for 1.5 s once within 3 m and below 2 m/s, then Descend at 2 m/s, easing to 0.6 m/s for the last 4 m. Off at touchdown: control goes back to the pilot, keyboard throttle is zeroed and the pilot's acro/angle mode is restored. RTH flies in angle mode and reuses the demo autopilot's body-frame velocity controller.
- HUD: blinking amber `RTH  CLIMB / HOME n m / HOLD / LANDING` under the compass. The key help line gains "H home".
- Test `rth_climbs_flies_home_holds_and_lands`: a real `Drone::update` sim from 190 m out, moving away, goes through every phase and lands within 4 m of the pad with no crash.

## Round 48: cracked props + repair (#90)

- A crash at 10 m/s or more (`HARD_CRASH_V`) sets `Drone.damaged`. It survives the respawn, and only a restart (R, a new race) or the repair clears it.
- While damaged, thrust is at 90 % and `prop_wobble` adds a small deterministic pitch/roll body-rate shake from incommensurate sines (no RNG), scaled by rpm. The hiss layer of the prop sound comes up about 1.8x with a 23 Hz flutter as an off-balance buzz.
- Repair: `repair_step` needs the quad landed (under 0.4 m AGL and 1 m/s) with throttle above 0.8 and full yaw for 2 s. Letting go resets the hold, and the motors are held off while the gesture runs so it doesn't take off.
- HUD: red `PROPS DAMAGED - LAND, HOLD THR + YAW TO REPAIR` with a green progress bar while holding.
- Test `hard_crash_cracks_props_until_the_repair_gesture`.

## Round 49: controller hotplug (#122)

- Bug fixed: unplugging the pad mid-flight left its last stick positions in `PAD_RAW`, so the quad kept flying the frozen sticks (often full throttle). The poll thread now publishes its open-node count (`PAD_OPEN`). `publish_pad_count` clears `PAD_RAW` when the last node goes, and the input falls back to the keyboard.
- Smooth handover: on a disconnect, the keyboard throttle is seeded with the last throttle flown, so the quad keeps roughly hovering instead of dropping.
- CAL is never touched by the poll thread, so the calibration survives an unplug/replug. The poll thread already rescanned js0–js3 every 500 ms.
- HUD: a 3 s fading notice, either `CONTROLLER CONNECTED - CALIBRATION KEPT / NOT CALIBRATED` or `CONTROLLER DISCONNECTED - KEYBOARD`. Edges come from `pad_edge(prev, now)`, so a second pad isn't a new connect.
- Tests `pad_hotplug_edges` and `unplugging_the_last_pad_drops_its_latched_sticks`. The container has no js device, so the HUD notice itself was not screenshot.

## Round 50: bird flocks (#110)

- Rural and alpine worlds get small V-form flocks of seven birds, one beside every fifth gate (35 m off the line), alternating between circling 25 m up and perched on the ground. Open freestyle sessions get four flocks on a 120 m ring.
- When the drone comes within 30 m of any bird, the whole flock bursts away from it and climbs, each bird peeling off at its own angle. After 7 s they fly back and settle into their V (boid-lite: seek the formation seat, plus a short-range separation push and a ground clamp).
- Birds are crow-sized silhouettes with flapping wings (folded when perched), frustum-culled and drawn within 300 m. They freeze while paused.
- Fixed a doubled `#[test]` from the terrain-realism commit that left the wind-loop WAV test unregistered and the test build with two warnings.
- Tests: `flock_scatters_near_the_drone_and_regroups`, `flocks_only_in_rural_and_alpine_worlds` (72/72 pass).

## Round 51: render scale (#121)

- New OPTIONS row RENDER SCALE (0.75x / 1.00x / 1.25x), saved in options.json as `rscale`. Older files load at 1.00x. KEY BINDINGS moved to row 15 and RECALIBRATE to row 16.
- At 0.75x or 1.25x the 3D scene renders into an offscreen target (with depth) at that multiple of the window size, then is stretched over the window with linear filtering. The HUD, menus and glare still draw at native resolution, so the text stays sharp. At 1.00x nothing changes: the scene draws straight to the window.
- The target is rebuilt when the window size or the scale changes. Headless hook: `BOSCO_RSCALE=<0|1|2>`.
- Test: `render_scale_sizes_and_old_options_default_to_native` (76/76 pass).

## Round 52: challenge medals (#99)

- Every challenge in `data/worlds.json` now carries a `challenge_targets` entry (name -> gold-tier seconds, generated per challenge: per-world base plus a name-hash jitter, 35-90 s). Older worlds without the key load an empty map and medall on the global ladder as before.
- `chal_medal()` awards bronze at the target, silver at 90 %, gold at 80 %; a run slower than the target medalls "NO MEDAL" on the finish card. Challenge courses medall on their target; races keep the DA_QuarryValley_SimpleLine ladder.
- The menu tags challenge rows with the medal the best ghost time earned against the target (gold/silver/bronze coloured), so a set ghost shows as [GOLD]/[SILVER]/[BRONZE] beside the name.
- Tests: `chal_medal_tiers_are_bronze_silver_gold`, `target_for_resolves_challenge_keys_only`, `every_challenge_carries_a_plausible_target` (80/80 pass).

## Round 53: photo mode (#97)

- F2 in flight toggles photo mode. The sim freezes (no race clock, no gates, no scoring, motor and wind sound muted), the HUD disappears, and a free camera starts where the view was.
- Controls: WASD move level, Q/E sink/rise, Shift moves fast, arrows or right-mouse drag look. The camera stays above the ground. ESC or F2 leaves, and the throttle is restored to what it was.
- In a race on a server there is no photo mode from the countdown until you have finished or the race is over; it ends by itself when a race starts.
- Enter or F12 saves the clean frame (no HUD, no hint) to `data/photos/YYYY-MM-DD_HHMMSS.png` (UTC), followed by a white shutter flash. data/photos/ is gitignored.
- Headless hooks: `BOSCO_PHOTO=1` starts in photo mode, `BOSCO_PHOTO_SNAP=<frame>` takes a photo on that frame.
- Test: `photo_camera_moves_level_and_names_files_by_time` (81/81 pass).

## Round 54: photo ceiling clamp (#97)

- Photo-mode free cameras are clamped by `photo_ceil()`: a hand's width above the ground (the floor margin round 53 already had) up to `PHOTO_CEIL_M = 600.0`, above the cloud layer where there is nothing to photograph.
- Tests: `photo97_ceiling_tests` covers the `photo_dir` attitude signs, the entry yaw/pitch roundtrip, level-heading flight, and the two-way clamp (85/85 pass).

## Round 55: screen readback without get_screen_data (#177)

- The photo snap and the BOSCO_SHOT / BOSCO_SHOT_ON_FINISH hooks now read the window with `read_screen()`, a plain `glReadPixels` call. They no longer use macroquad's `get_screen_data()`.
- `get_screen_data()` creates a new render texture on every call and never frees it. It also binds that texture with a raw `glBindTexture` that miniquad's texture cache doesn't see, so the next frame can draw with the wrong texture bound. That fits the three-band frame that #177 reports right after a snap.
- vendor-mq is untouched.
- The #177 artifact doesn't reproduce on this machine's Xvfb/Mesa, before or after the change, at render scales 0.75x, 1x and 1.25x. The saved photo and the following frame's shot are both clean here. Please confirm on the setup that showed it.
- cargo test 85/85.

## Round 56: grab_screen binding restore (#177)

- Vendored macroquad's `grab_screen()` bound its scratch texture with raw `glBindTexture` behind miniquad's texture-cache back and never restored it, so the frame after any `get_screen_data()` call could draw with the wrong texture bound (the three-band frame #177 reported). It now saves `GL_TEXTURE_BINDING_2D` and restores it after the copy.
- Complements round 55: the game itself no longer uses `get_screen_data()`; this makes the API correct for every caller.
- Verified on the setup that reproduces the artifact: the frame after a snap is clean with the fix, banded without it.

## Round 57: scatter stays out of water and structures (#182)

- New `scatter_blocked(p, r, landmarks, structs)`. A ground item is rejected when its footprint (with its radius as margin) overlaps a landmark box or a freestyle structure and the ground there is below that box's top. One rule covers the water slabs (harbour, inlet, lake, oasis, river, pond, pool), buildings and freestyle walls/tunnels/crates. The Fjordland sea slab, which lies under the island, still lets trees grow on the island.
- Trees, boulders, barriers and crates (`build_obstacles`) and the faceted valley rocks (`build_rocks`) both use it, in all worlds. Freestyle now builds its structures first and the scatter second, so it can avoid them. Rejected rocks still consume their random draws, so the other rocks keep their old spots.
- Test: `scatter_stays_out_of_water_buildings_and_structures` (synthetic pond/hall/crate/sea cases plus six real worlds with their landmarks and freestyle structures). cargo test 86/86. A top-down AlpineRide shot shows the lake clear of pines.

## Round 57: start gate frame + freestyle separation (#181)

- (Gates and arch are made in `src/gates.rs` today.) The start arch's top bar used to stop 1.6 m short of each post (and float 2.5 cm above them), so the frame read as three pieces. `start_arch_frame()` now overlaps bar and posts in both axes; two unit tests pin the overlaps and the beacon seating.
- The runway, arch and beacon draw only on race courses: freestyle (an open playground) keeps no start gate or pad.
- `BOSCO_CAMPOS`/`BOSCO_CAMTGT` park the camera for close-up geometry checks; the verification shots are `out/gate181{a,b,c,f}.png`.
## Round 58: water you can splash through (#183)

- A landmark counts as water when it's a flat slab (at most 2 m tall, at least 10 m wide) and clearly blue. That covers the harbour, inlet, lake, oasis, Seine, river and pool. The frozen pond is pale, so it stays ice. The surface height is the slab's exact top.
- Crossing the surface in either direction throws a crown of droplets (more and faster for a faster crossing; they fall under gravity and fade) and plays a synthesised splash: a hiss, a falling plunk and a short bubbly tail. The splash is louder at speed.
- While under the surface the quad gets exponential drag, 1.6/s horizontal and 2.4/s vertical, so it slows visibly on the HUD speed. Water is never solid. A restart teleport out of the water doesn't count as a crossing.
- Headless hook: `BOSCO_WATER_DROP=<tick>` drops the quad into the deepest visible water. In the AlpineRide lake the log shows entry at 14 m/s and exit at 11 m/s.
- Test: `water_slabs_splash_and_drag_but_are_not_solid`. cargo test 92/92.

## Round 59: ground stops reading as one repeating pattern (#180)

- New `ground_uv`: the ground texture is turned off the grid axes (17 deg, or 35 deg in snow worlds), then bent by two octaves of value-noise domain warp (~70 m and ~28 m). Rows of repeats curve and change direction instead of running in straight lines across the basin. Neighbouring vertices stay close in UV, so there's no tearing between cells.
- Snow worlds: the snow texture was decoded from a road and carries tyre strips at u 0.19–0.34 and 0.69–0.84. Its u is now folded with a continuous triangle wave into the clean band 0.37–0.63, so only plain snow grain is ever sampled. The strips are gone from the snowfield, and the worn course ribbon keeps its tracks.
- New `ground_shade`: broad ~80 m light/dark patches in every world, plus long wind-drift bands in snow, stretched along the wind direction. Shade only darkens (0.82–1.0), because vertex colours clamp.
- Per-world textures, tile sizes and the course ribbon are unchanged. Checked with a WinterMood FPV shot (no strips), a WinterMood top-down before/after and a QuarryValley top-down.
- Test: `ground_uv_breaks_the_grid_and_snow_avoids_the_strips`. cargo test 93/93.

## Round 60: gate bands and flags (#77)

- A 128x16 strip of coloured bands on the frame bars through `bar3d`'s texture slot, and a flag on each post, facing the direction of travel.
- The fog shader multiplies vertex colour x texture, so the colour-blind flown/next feedback survives as a tint on top (`frame_tint`).
- `BOSCO_GATECAM=n[,dist]` parks the camera in front of gate n (default 14 m) so the colours can be checked at distance and up close.

## Round 61: scatter lands on the map (follow-up to #184)

- **Bug fix, big visible change.** `build_obstacles`, `build_freestyle` (scattered clusters) and `ground_foliage` scaled a 24-bit xorshift value by `3.0518e-5`, which is a 15-bit scale. Their "0..1" was really 0..512, so almost every tree, boulder, barrier and crate, the scattered freestyle clusters and most ground foliage landed hundreds of km off the map. AlpineRide had 1 pine in reach. Now it's 0..1, and the worlds get the forests, rock fields and clusters their profiles asked for (AlpineRide: ~410 pines carrying the #194 leaf cards). The race-line keep-out and the #182 water/structure keep-outs still apply. The demo lap through AlpineRide hits no obstacles.
- main had 2 failing tests from #194. `ground_foliage_stays_off_the_race_line_and_in_the_keep_outs` passes now that the foliage lands where the keep-outs are. `foliage_mesh_is_two_sided_and_deterministic` expected 6 indices per card, but `add_card` indexes each quad in both windings (12). The assertion is corrected.
- New test `foliage_fits_u16_indices_in_every_world`: with the denser worlds, the single foliage mesh still fits in u16 indices in six worlds. cargo test 101/101.

## Round 62: prop wash on the ground (#34, #86)

(Replaced by `src/downwash.rs`, see "Rotor wash" at the end.)

- Below 3 m above the ground (or above the water surface) the downwash throws a ring of small grains out from under the quad. They spread along the ground, slow down, settle and fade in under a second. The rate goes up toward the ground and with throttle (`wash_rate`), and it's capped at 360 live grains. Nothing comes off while the quad sits on the pad.
- The tint comes from the world (`wash_color`): its ground colour for dust, sand and gravel, white in snow worlds, and white-blue spray over water.
- Snow worlds (#86): while the wash is strong, a pale scoured disc with a brighter swept arm is left on the snow every 0.25 s. Each mark fades over 2.5 s, and at most 16 are kept.
- Headless hook: `BOSCO_WASH_LOW=1` pins the quad 1.2 m above the ground once the race is live. Checked in WinterMood and the old desert.
- Test: `prop_wash_kicks_up_near_the_ground_only`. cargo test 102/102.

## Round 63: city windows light up at night (#107)

- In City-kind worlds with NIGHT MODE on, every building-sized landmark box (at least 6 m tall and 4 m wide each way) gets lit windows on all four faces. There is one row per 3 m floor and one column per 2.6 m. About a third of the windows are lit: two tungsten shades plus the odd cool TV-blue one. Unlit windows are left out so the facade shows. Sheds, poles and day palettes get nothing.
- The windows are generated quads (no texture), batched into a few meshes (16k-vertex chunks for u16 indices). They're built once per world/seed and drawn after the landmarks, under the fog material.
- Checked headless with Paris at night (`BOSCO_WIDX=16 BOSCO_NIGHT=1`): 810 lit windows.
- Test: `city_windows_light_a_share_of_each_facade`. cargo test 103/103.

## Round 64: neon signs in Paris at night (#113)

- (Gone with the old Paris.) With NIGHT MODE on in Paris, the ten building-sized landmarks closest to the race line each carry a vertical blade sign. Each sign sticks 1.3 m out of the facade that faces the course, a little above half way up, so you see it head-on when flying down the street. A sign has a dark frame, a bright neon panel on each side (pink, cyan, green, yellow, violet) and a soft glow halo. One sign buzzes on and off.
- They're drawn as frustum-culled boxes after the landmarks. Daytime and other worlds are unchanged.
- No rain pass exists yet (#84), so the wet-ground reflection from the issue has nothing to hook into. It can follow once rain lands.
- Test: `neon_signs_hang_on_paris_facades_facing_the_course`. cargo test 104/104. Checked with a Paris night chase shot.

## Round 65: rain in Paris and Fjordland (#84)

(The new Fjordland, Stormfjord, is damp but dry; the arena WindyMeadow kept the rain.)

- Rain falls in Paris and Fjordland, picked through the #35 weather hook (`rain_world`), so per-world selection stays in one place.
- Screen-space streaks: 320 slanted streaks falling at 900–1600 px/s.
- Wet ground: the ground tint is 20 % darker in rainy worlds (`RAIN_WET`).
- Soft rain bed: a synthesised 6 s loop (hiss, low rumble, droplet ticks) whose tail is cross-faded into its head so the seam is silent. It plays only in rainy worlds, fades in and out, and goes quiet in the menu and on pause.
- Tests: the loop is ≥ 4 s, the byte-rate is sample_rate × block_align, and the loop seam is smooth. Wet tint applies only to rainy worlds.

## Round 67: sun shafts through the AlpineRide pines (#85)

- In AlpineRide by day, up to 12 soft beams of light slant down the sun direction through the crowns of the nearest pines in front of the camera, out to 280 m. Each beam is a camera-facing ribbon that fades in at the canopy and out toward the ground, and it slowly breathes as if branches sway.
- Fake occlusion: the beams fade with view angle. They are strongest when you look toward the sun and gone when the sun is behind you. Distant beams widen and fade.
- Drawn with the glare's additive blend but depth-tested, so hills and trunks still hide them. Off at night, in every other world, and whenever the sun is higher than about 45 degrees.
- Test: gating by world, night, sun height and view direction; ribbon geometry fades at both ends; only trees get shafts.

## Round 68: terrain LOD beyond 600 m (#119)

- The static terrain mesh now decimates with distance: any 2x2 block of height cells whose four cell centres all sit beyond 600 m from the world origin is sampled at every second vertex and drawn as one quad instead of four, cutting the index count from 307200 to 143472 (-53%).
- The all-four-cells rule is what keeps the horizon solid: a block only goes coarse when it is entirely outside the ring, so no fine cell is left wedged against a coarse neighbour and no crack opens at the boundary.
- Cliff material follows the same rule (roughness is evaluated over the doubled cell), so the quarry walls decimate with the ground.
- Test: the coarse law (parity + all-four-cells) and a tiling law proving every cell is covered exactly once, coarse or fine.
## Round 68: harbour water shimmer (#82)

- Water slabs (the SanCarlo harbour, plus any other flat blue water slab, via `is_water`) get an animated surface. A vertex-coloured grid sits 3 cm above the slab top, with cells every 4 m and at most 48 per side.
- Each vertex's brightness comes from two crossed sine "normal maps" scrolling against each other, a slow third wave, and a sparse glint where the crests line up. Brightness stays within 0.82–1.18 of a slightly darkened base, so vertex colours never clip.
- The grid is rebuilt every frame, and only for slabs in view. It needs no shader or texture.
- Test: the grid fits u16, sits on the slab, changes over time, and brightness stays in range.

## Round 69: harbour boats in SanCarlo (#108)

- Three small blocky boats run their own elliptical loops on the biggest SanCarlo water slab at about 3.5 m/s, two in one direction and one the other way. Each has a coloured hull, a deck, a white cabin with a window, and a mast. They bob and rock gently on the swell, and are drawn 1.6x so they read from the course.
- Each boat trails a wake: a strip of quads along the last 5 s of its path, bright at the stern and widening and fading back into the water colour.
- Purely decorative: there's no collision, and they're frustum-culled.
- Test: boats stay inside the slab, move slowly and face their direction of travel. The wake fades from bright to water colour.

## Round 72: living forests (#215)

- Ages: trees now scatter in four ages, sapling (0.5x), young (0.75x), mature (1x) and overgrown (1.3x). The age comes from a stable per-position hash (`tree_age_at`), so the collision radius scales with it and stays honest.
- Silhouettes: one `tree_parts` list drives the cube draw, the leaf cards and the sun shafts.
  - Broadleaf: a tapered two-piece trunk with a branch, and a main crown plus three to five offset canopy volumes (more with age).
  - Pine: a tapered trunk and three to six stepped, slightly offset tiers. Snow worlds put snow caps on the tiers, and some older pines have a broken leader (a bare grey spike).
  - Palm: a leaning, ringed trunk, crossed fronds with drooping tips, coconuts, and a dead-frond skirt on older palms.
  - DeadTree: now a weathered snag, with silver wood, clinging dark bark, a splintered top and broken stubs.
- Materials: each species has its own bark tint (grey-brown, red-brown, tan rings, silver), with per-tree variation. Canopies are brighter on the sun side and darker on the shade side, and young foliage is brighter and yellower than old.
- Species mix: no world is a monoculture any more, and snags are at most one pick in six.
  - Alpine: mostly pines, the odd broadleaf, rare snags.
  - Rural: broadleaf-led with pines.
  - Desert and SanCarlo: palms.
  - Industrial and Quarry: mixed.
- Leaf cards (#184) now ride the canopy volumes. Shafts (#85) start from `canopy_center`. The #182 keep-outs are unchanged.
- Frame time in AlpineRide, race start to frame 600 on the headless box: 32.5 / 34.4 s against main's 29.8 / 32.3 s, about +7 %.
- Tests: mixed ages in the scatter, no monocultures, sparse snags, several silhouettes per species, layered canopies, parts inside the collider height. The WinterMood pine-only assertion became "pine-dominated".

## Round 75: spectate your best run (#44)

- S on the results card replays the saved best ghost under a free camera: orbit by default (arrows steer yaw and elevation, C swaps to a chase cam trailing the ghost), ESC or a click bails back to the menu.
- The replay loops: playback time wraps into the ghost's recorded range instead of freezing on the last frame, and the 6 s auto-restart holds while spectating.
- Headless hooks: BOSCO_SPECTATE=frame enters spectate at that frame, BOSCO_SPECTATE=frame:chase starts on the chase cam.
- Test: wrap law, chase trails behind and aims ahead, orbit radius/height/aim, None outside the recording. 135/135 release tests.

## Round 76: course-side furniture (#41)

- Sponsor banner poles and three-tyre stacks stand between every second gate, alternating sides and kinds, just outside the obstacle keep-clear band and seated on the terrain.
- Purely cosmetic: brushing a banner whips its cloth (the whip impulse feeds the banner wind law); brushing a tyre stack topples it one tyre at a time, each tyre starting 0.12 s after the one below and taking 0.5 s, rotating about the stack base toward the impact. No push-out, no damage; nothing spawns in freestyle.
- BOSCO_FURNDBUG logs the placed pieces.
- Test: whip decay + topple stagger law, tyre offsets fall over toward the impact, placement law. 143/143 release tests.

## Round 77: guided training course (#38)

- The HOME tab TRAINING row starts a guided quarry course: hover over the pad ahead, fly through the ring, complete one flip.
- Each step shows a cyan hint line with a step counter and completes on action; K skips; no timer; collisions are forgiving (obstacle hp set to infinity so nothing breaks); a mustard target ring marks the gate step; STEP DONE / TRAINING COMPLETE flash on completion.
- The hover zone+speed+hold law, the gate plane-crossing law and the clamped step advance are pure functions and unit-tested.
- BOSCO_TRAIN reproduces the run headless. 147/147 release tests.

## Round 78: the CONNECT CONTROLLER screen is never a dead end (#229, seed item 3)

- Repro: start with no calibration file and no `BOSCO_NOCAL`, on a machine with no `/dev/input/js*` node. The first-run screen selected GAME CONTROLLER, and ENTER walked into an axis check on a device that doesn't exist.
- Fix:
  - With no device present, SKIP is pre-selected, so ENTER goes straight into the game.
  - ESC on that screen also skips.
  - GAME or RADIO with no device now stays put, moves the cursor to SKIP and shows a hint instead of starting an empty axis check.
  - The screen says "or press ENTER on SKIP / ESC to fly with the keyboard".
- With a controller plugged in, the calibration walk is unchanged.
- Test: the `cal229_tests` choice table (`cal_phase1_pick`).

## Round 78: VTX pass leaves the GL state in peace (#229 seed 1)

- With the analog VTX post pass on, the raw-GL pass used to leave unit 0 bound to a VTX texture with blend disabled, so the first 2D draw after the blit sampled the wrong texture unblended: the HUD rendered as solid white blocks under llvmpipe.
- The pass call site now saves the real unit-0 texture binding and the blend state before the pass and restores both after the blit. Depth test and cull stay as the pass left them on purpose: re-enabling them made the whole 2D HUD vanish, and the residual mismatch is harmless because the next 3D draw re-syncs those caches.
- Proof: BOSCO_VTX=1 BOSCO_VTXP=2 renders the HUD crisp with the pass active; the same shot before the fix showed white-block glyphs.

## Round 79: one prop-wash system per surface (#229, seed item 2)

(Replaced by `src/downwash.rs`, see "Rotor wash" at the end.)

Two prop-wash effects used to fire together over snow by accident: the
radial dust puffs from #34/#86 (which run on every surface) and the snow
spray bursts with their own swirl marks. `wash_kind(snow, over_water)` now
makes the choice explicit: dry snow runs the spray (and its swirl marks),
every other surface, including open water in a snow world, runs the puffs.
The older duplicate swirl marks were removed because the spray system draws
its own. `BOSCO_WASH` still forces the spray anywhere for headless checks.
Tests: `washsel229_tests` (every world in worlds.json gets exactly one
system, chosen by its palette). 150/150 tests pass.

## Round 80: the HUD is a real FPV OSD (#21)

The telemetry stack now follows real FPV OSD conventions (Betaflight OSD
docs and guides: battery pack top left with the power readouts under it,
flight mode centred under the top element, altitude and speed in the
bottom corners, warnings centred). Battery + icon top left, V/c and A+RPM
under it, ARMED and the wind row below those; MODE/PROFILE centred under
the compass tape; ALT/SPD/ANG (plus race label, trick score and target when
live) in a bottom-left corner stack on a fixed 22 px pitch via
`osd_corner_row()`; the title demoted to a quiet bottom-centre tag; the
duplicate top-right RPM row deleted. Centre crosshair, horizon ladder, race
stack and minimap untouched. Tests: `osd21_tests`. 152/152 tests pass.

## Round 80: demo autopilot no longer stalls at a gate (#229, seed item 4)

The seed-4 shot matrix (22 worlds x VTX presets 0-4 x day/night, 220
headless shots at frame 300) found no black frames, NaN geometry, missing
minimaps or panics. The one fault was the dev demo autopilot: at the low
frame rates of the VTX pass under llvmpipe it sometimes drifted onto the
start gate's plane, its heading to the gate centre became undefined, and it
spun in place inside the gate (race never started; 5 of the first 150 shots).
`Gate::demo_aim` now steers at a point 4 m past the opening while in front
of the gate, and if the quad ends up past the plane without the gate
counting, at a point 10 m back in front of it so it comes round again.
A full QuarryValley demo lap still clears every gate. Tests:
`demoaim229_tests`.

## Round 82: Fjordland gates sit on the island again (#229, seed item 4)

Second finding from the seed-4 shot matrix: every Fjordland race shot was
stuck before the start gate. The island dome that lifts Fjordland above its
sea slab (up to 46 m over the course centre) was added to the height field
only, so the gates, built at flat-world height, sat up to 40 m inside the
island and the course could not be flown. `island_dome(world, x, z)` is now
shared by the terrain and the race setup, which raises each gate by the
dome height under it. The demo now clears all 19 Fjordland gates.
(Dome, picture and test went with the old map; see Stormfjord in
docs/PLACES.md.)

Seed-4 matrix summary (22 worlds x VTX presets 0-4 x day/night, frame 300):
no black or white frames, no NaN geometry, no panics besides the expected
no-ALSA audio thread, and the minimap was present in every shot. The other
odd frames (a bright vertical streak, black bars near the lens) were the
camera brushing a gate post or course-side pole while the demo was slowed
by the VTX pass on llvmpipe, not render faults.

## Round 83: #217 shot pairs completed for the last five worlds

The #217 revamp had before/after pairs in `docs/worlds/`
for maps that were made anew since. QuarryValley, AlpineRide,
WinterMood, Rudersdorf and Fjordland now have the same treatment: the
"before" build is `658f1f4~1` (before the all-worlds dressing upgrade),
the "after" build is current main, and both states of a pair share one
camera pose so the diff is honest.

(The pairs of Rudersdorf and Fjordland went with the old maps.)

WinterMood and Rudersdorf ship top-pose pairs only: the low chase pose
renders at ~5 min/frame under llvmpipe on those two worlds (foliage SSS
and rail geometry), while the top pose completes in seconds.

The landmark-set half of the acceptance criterion is machine-checked by
`landmark_sets217_tests`: the nine #217 worlds must not produce identical
`build_landmarks` geometry lists, pairwise.

## Round 84: BOSCO_FT frame-time probe (#217 acceptance harness)

`BOSCO_FT=1` makes the main loop print the mean per-frame milliseconds over
the last 60 frames (`ft frame N ms X.X`). Added because the #217
pre/post-revamp frame-time acceptance check could not be resolved with
heartbeat frame counts on this box: same-binary variance spanned 1.7x (new)
to 26x (old) under llvmpipe, and one old-binary run never left pre-update so
its sample was menu render, not flight render. The comparable live-state
samples (new 80-81 frames/180 s vs old 81/180 s) agree within 1%, which is
consistent with the 10% claim but too noisy to prove it here. #217 stays open
for the human eyeball pass and a quiet-machine rerun with this probe.

## Round 85: BOSCO_STATS structural frame-cost hook (#217 acceptance harness, round 2)

Wall-clock frame time on this box varies 1.7x-26x between runs of the same
binary (llvmpipe), which swamps the geometry effect of the map fixes, so
#217's acceptance check got a deterministic proxy instead: `BOSCO_STATS=1`
prints draw calls / vertices / indices per frame after boot, counted in the
single post-frustum-cull funnel (`draw_mesh` in vendor-mq).

Old baseline 715a480 (pre-map-fix) vs current main, headless, same frames:
QuarryValley frame 12 = 214/144322/407328 old vs 226/213327/336474 new;
SanCarlo frame 3 = 423/472812/1350810 old vs 459/706099/1202352 new.
Net: +6-9% draw calls and +48% vertices but -11..-17% indices - the revamp
trades vertex setup for fewer triangles rasterized, which is the side that
matters on a fill-rate-bound real GPU. Same commit fixes two tests that the
pilot-station merge shipped failing (whoop mass floor, pad link-quality
rounding). #217 stays open only for the human eyeball pass.

## Round 86: the 1.87 msrv is real again (#260)

`Cargo.toml` declares `rust-version = "1.87"`, but the terrain LOD quad
sort used `slice::as_chunks_mut::<6>` - stabilised in 1.88 - so
`cargo +1.87.0 test` died with E0658 at the sort. The sort is now an index
permutation with the identical stable spatial ordering (and the same
remainder-tail behaviour as `as_chunks_mut`). Both toolchains checked:
1.87 reproduces the error before and compiles after; 1.100.1 builds with
zero warnings and 318/318 tests green. PR #264.

## Round 87: browser version reachable from the LAN when asked (#261)

`bosco-web` in docker-compose.yml published only on 127.0.0.1:8090, so a
NAS or home-server install could not be opened from another device without
editing the file. The bind address is now `${BOSCO_WEB_BIND:-127.0.0.1:8090}`:
the default stays local-only, and `BOSCO_WEB_BIND=0.0.0.0:8090` (or one LAN
address) opens it up. web/README.md documents it, plus how to put an HTTPS
reverse proxy or a `cloudflared` tunnel in front so `/ws` multiplayer works
over `wss://`. No game code changed.
