//! Cockpit alarms of the fixed-wing aircraft, in the style of Boeing or of
//! Airbus (OPTIONS > AUDIO). Three steps: `Watch` turns the aircraft and the
//! ground ahead into plain numbers, `Monitor` decides which one alarm is due,
//! `Alarms` plays it. The sounds are made by tools/alarm_sounds.py.
use super::*;
use macroquad::audio::{PlaySoundParams, Sound, play_sound, set_sound_volume, stop_sound};

pub const SETS: [&str; 3] = ["OFF", "BOEING", "AIRBUS"];
pub const DEFAULT: usize = 1;
const AIRBUS: usize = 2;

pub fn default_set() -> usize {
    DEFAULT
}

/// The most urgent first: only one is heard at a time.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Alarm {
    Stall,
    PullUp,
    /// rising ground ahead: TERRAIN
    Ground,
    SinkRate,
    Overspeed,
    /// battery empty, or the airframe damaged
    Master,
    BankAngle,
    DontSink,
    Retard,
    /// height above the ground, index into `CALLS`
    Call(u8),
    /// return to home has given the aircraft back
    ApOff,
    /// low battery
    Caution,
}
use Alarm::*;

/// The calls are in feet; a model a tenth of the size hears them at a tenth
/// of the height in metres.
const CALLS: [f32; 5] = [5.0, 4.0, 3.0, 2.0, 1.0];
const CALL_NAMES: [&str; 5] = ["50", "40", "30", "20", "10"];

/// (file, seconds) by set. The browser only learns the length of a sound when
/// it has decoded it; a test compares these with the files.
const FILES: [[(&str, f32); 16]; 2] = [
    [
        ("b_shaker", 0.8),
        ("b_pull_up", 1.069),
        ("b_terrain", 1.244),
        ("b_sink_rate", 1.344),
        ("b_clacker", 1.0),
        ("b_bell", 1.0),
        ("b_bank_angle", 1.547),
        ("b_dont_sink", 1.378),
        ("b_10", 0.384), // no RETARD here
        ("b_50", 0.423),
        ("b_40", 0.385),
        ("b_30", 0.351),
        ("b_20", 0.446),
        ("b_10", 0.384),
        ("b_ap_off", 1.5),
        ("b_caution", 0.66),
    ],
    [
        ("a_stall", 1.95),
        ("a_pull_up", 0.896),
        ("a_terrain", 0.943),
        ("a_sink_rate", 1.255),
        ("a_crc", 1.2),
        ("a_crc", 1.2),
        ("a_bank_angle", 1.477),
        ("a_dont_sink", 1.165),
        ("a_retard", 0.444),
        ("a_50", 0.408),
        ("a_40", 0.37),
        ("a_30", 0.355),
        ("a_20", 0.403),
        ("a_10", 0.264),
        ("a_ap_off", 1.5),
        ("a_chime", 0.7),
    ],
];

impl Alarm {
    fn slot(self) -> usize {
        match self {
            Stall => 0,
            PullUp => 1,
            Ground => 2,
            SinkRate => 3,
            Overspeed => 4,
            Master => 5,
            BankAngle => 6,
            DontSink => 7,
            Retard => 8,
            Call(i) => 9 + i.min(4) as usize,
            ApOff => 14,
            Caution => 15,
        }
    }
    /// Goes on for as long as its reason does.
    fn looped(self) -> bool {
        matches!(self, Stall | Overspeed | Master)
    }
    fn name(self) -> &'static str {
        match self {
            Stall => "STALL",
            PullUp => "PULL UP",
            Ground => "TERRAIN",
            SinkRate => "SINK RATE",
            Overspeed => "OVERSPEED",
            Master => "MASTER WARNING",
            BankAngle => "BANK ANGLE",
            DontSink => "DON'T SINK",
            Retard => "RETARD",
            Call(i) => CALL_NAMES[i.min(4) as usize],
            ApOff => "AUTOPILOT OFF",
            Caution => "CAUTION",
        }
    }
}

/// Where the flight path meets the ground.
#[derive(Clone, Copy, Debug)]
pub struct Impact {
    /// seconds away
    pub t: f32,
    /// speed into the ground there
    pub into: f32,
    /// seconds the aircraft needs to bend its path along the ground
    pub bend: f32,
    /// the ground comes up more than the aircraft goes down
    pub rising: bool,
}

/// What the alarms need to know about one frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Flight {
    /// flown by the pilot, who hears the cockpit: not in a menu, paused,
    /// disarmed, crashed, finished or in front of a replay
    pub live: bool,
    /// on the launcher, the wheels or the belly
    pub down: bool,
    /// put somewhere else since the last frame
    pub moved: bool,
    pub stall: bool,
    /// airspeed, stall speed, top speed in level flight
    pub air: f32,
    pub vs: f32,
    pub top: f32,
    /// climb rate, altitude, height of the belly above the ground
    pub climb: f32,
    pub alt: f32,
    pub height: f32,
    /// hardest touchdown it survives
    pub land_v: f32,
    pub impact: Option<Impact>,
    /// bank angle and rates of roll and pitch, all without a sign
    pub bank: f32,
    pub roll_rate: f32,
    pub pitch_rate: f32,
    pub thr: f32,
    /// gates still to come: nobody lands now
    pub course: bool,
    pub autopilot: bool,
    pub damaged: bool,
    pub soc: f32,
}

/// A condition that has to last before it counts, and to be gone for a while
/// before it doesn't.
#[derive(Clone, Copy, Default, Debug)]
struct Held {
    on: bool,
    t: f32,
}

impl Held {
    fn set(&mut self, now: bool, dt: f32, after: f32, off: f32) -> bool {
        self.t = if now == self.on { 0.0 } else { self.t + dt };
        if self.t > if self.on { off } else { after } {
            *self = Held { on: now, t: 0.0 };
        }
        self.on
    }
}

/// seconds after a respawn or a launch in which only a stall is worth a word
const SETTLE: f32 = 1.2;
/// how long bell and chime ring, and how soon an empty battery rings again
const RING: f32 = 3.0;
const RING_AGAIN: f32 = 25.0;

#[derive(Clone, Debug, Default)]
pub struct Monitor {
    /// what is heard, for how much longer (loops: until the reason is gone)
    now: Option<(Alarm, f32)>,
    /// seconds since the flight became live
    since: f32,
    stall: Held,
    pull: Held,
    terrain: Held,
    sink: Held,
    fast: Held,
    bank: Held,
    landing: Held,
    /// seconds until one may be heard again, by slot
    wait: [f32; 16],
    /// since leaving the ground: seconds, lowest and highest altitude
    launch: Option<(f32, f32, f32)>,
    /// next height to call, how often RETARD was said
    call: u8,
    retards: u8,
    autopilot: bool,
    /// seconds the end of the autopilot is still news
    handed: f32,
    ring: f32,
    /// these outlive a crash: already told about the damage, the battery
    /// (1 low, 2 very low)
    told_damage: bool,
    told_soc: u8,
}

impl Monitor {
    /// Silence at once, and everything forgotten that belongs to one flight.
    pub fn hush(&mut self) {
        *self = Monitor { told_damage: self.told_damage, told_soc: self.told_soc, ..Monitor::default() };
    }

    /// One frame. Returns what is to be heard now and if it starts anew.
    pub fn step(&mut self, f: &Flight, set: usize, dt: f32) -> (Option<Alarm>, bool) {
        self.told_damage &= f.damaged;
        if f.soc > 0.2 {
            self.told_soc = 0;
        }
        if !f.live || f.moved || set == 0 {
            self.hush();
            return (None, false);
        }
        if f.down {
            // the way up is watched from here
            self.hush();
            self.launch = Some((0.0, f.alt, f.alt));
            return (None, false);
        }
        self.since += dt;
        for w in &mut self.wait {
            *w = (*w - dt).max(0.0);
        }
        let due = self.due(f, set, dt);
        // more urgent ones cut in, others wait for the end of the word
        if let Some((a, left)) = &mut self.now {
            *left -= dt;
            let over = if a.looped() { due != Some(*a) } else { *left <= 0.0 };
            if over || due.is_some_and(|d| d < *a) {
                self.now = None;
            }
        }
        let start = self.now.is_none() && due.is_some();
        if let Some(a) = due.filter(|_| start) {
            let secs = FILES[set.min(AIRBUS) - 1][a.slot()].1;
            self.now = Some((a, secs));
            self.said(a, secs, f);
        }
        (self.now.map(|n| n.0), start)
    }

    /// The most urgent alarm that has a reason and isn't on its pause.
    fn due(&mut self, f: &Flight, set: usize, dt: f32) -> Option<Alarm> {
        // in the flare just above the ground a stall is a landing
        let stall = self.stall.set(f.stall && f.height > 0.5, dt, 0.12, 0.3);
        // level flight at full throttle stays below this, a dive doesn't
        let fast = self.fast.set(f.air > f.top * if self.fast.on { 1.04 } else { 1.12 }, dt, 0.25, 0.2);
        let hit = f.impact.filter(|i| i.into > f.land_v * 1.15);
        let within = |react: f32, k: f32| hit.is_some_and(|i| i.t < react + k * i.bend);
        let pull = self.pull.set(within(0.3, 0.5), dt, 0.06, 0.25);
        let soon = within(0.6, 0.7);
        let rising = hit.is_some_and(|i| i.rising);
        let terrain = self.terrain.set(soon && rising, dt, 0.15, 0.4);
        let sink = self.sink.set(soon && !rising, dt, 0.15, 0.4);
        // rolls, loops and steep turns move on; this is a bank nobody flies
        let lost = f.bank > 1.3 && f.climb < -1.0 && f.roll_rate < 1.2 && f.pitch_rate < 0.9 && f.height < 60.0;
        let bank = self.bank.set(lost, dt, 0.7, 0.3);
        let settled = self.since > SETTLE;

        // height lost again right after the launch, with the motor on; on a
        // course the first gate may well be below the pad
        let mut dropped = false;
        if let Some((t, low, top)) = &mut self.launch {
            *t += dt;
            *top = top.max(f.alt);
            dropped = !f.course && *top - f.alt > 0.8 + 0.25 * (*top - *low) && f.climb < -0.8 && f.thr > 0.3;
            if *t > 8.0 || f.height > 12.0 || f.thr < 0.1 {
                self.launch = None;
            }
        }

        if f.damaged && !self.told_damage && settled {
            self.told_damage = true;
            self.ring = RING;
        }
        if f.soc <= 0.0 && settled && self.wait[Master.slot()] <= 0.0 {
            self.wait[Master.slot()] = RING_AGAIN;
            self.ring = RING;
        }
        self.ring = (self.ring - dt).max(0.0);

        // the end of return to home, by the pilot or by itself
        let ap_off = self.autopilot && !f.autopilot;
        self.autopilot = f.autopilot;
        self.handed = if ap_off { 1.0 } else { (self.handed - dt).max(0.0) };

        let low = if f.soc < 0.05 { 2 } else { (f.soc < 0.12) as u8 };
        let say = self.landing_call(f, set, dt);
        let free = |a: Alarm| self.wait[a.slot()] <= 0.0;
        [
            (Stall, stall),
            (PullUp, pull && free(PullUp)),
            (Ground, terrain && settled && free(Ground)),
            (SinkRate, sink && settled && free(SinkRate)),
            (Overspeed, fast),
            (Master, self.ring > 0.0),
            (BankAngle, bank && free(BankAngle)),
            (DontSink, dropped),
            (say.unwrap_or(Retard), say.is_some()),
            (ApOff, self.handed > 0.0),
            (Caution, low > self.told_soc && f.soc > 0.0 && settled),
        ]
        .into_iter()
        .find(|a| a.1)
        .map(|a| a.0)
    }

    /// Heights on the way down to a landing.
    fn landing_call(&mut self, f: &Flight, set: usize, dt: f32) -> Option<Alarm> {
        if f.height > CALLS[0] + 2.0 {
            (self.call, self.retards) = (0, 0);
        }
        let approach = !f.course && f.thr < 0.45 && f.air < 2.1 * f.vs && f.climb < -0.15 && f.climb > -1.15 * f.land_v && f.bank < 0.6;
        if !self.landing.set(approach, dt, 0.4, 0.4) {
            return None;
        }
        // the lowest one passed counts, the ones before it are history
        let passed = CALLS.iter().filter(|&&h| f.height <= h).count() as u8;
        if passed > self.call {
            return Some(Call(passed - 1));
        }
        // the throttle belongs shut now; once as a reminder, then as an order
        let shut = f.thr < 0.08;
        let retard = set == AIRBUS && f.height < 1.6 && self.wait[Retard.slot()] <= 0.0 && self.retards < if shut { 1 } else { 3 };
        retard.then_some(Retard)
    }

    /// Book-keeping for an alarm that starts, `secs` long.
    fn said(&mut self, a: Alarm, secs: f32, f: &Flight) {
        let w = &mut self.wait;
        match a {
            // over and over, with a breath in between
            PullUp => {
                w[a.slot()] = secs + 0.1;
                // no milder words right behind it
                w[Ground.slot()] = 3.0;
                w[SinkRate.slot()] = 3.0;
            }
            Ground | SinkRate => {
                w[Ground.slot()] = secs + 2.5;
                w[SinkRate.slot()] = secs + 2.5;
            }
            BankAngle => w[a.slot()] = secs + 5.0,
            DontSink => self.launch = None,
            Retard => {
                w[a.slot()] = secs + 0.6;
                self.retards += 1;
            }
            Call(i) => self.call = i + 1,
            ApOff => self.handed = 0.0,
            Caution => self.told_soc = if f.soc < 0.05 { 2 } else { 1 },
            Stall | Overspeed | Master => {}
        }
    }
}

/// Follows the aircraft from frame to frame and looks along its path.
#[derive(Default)]
pub struct Watch {
    pos: Vec3,
    vel: Vec3,
    class: usize,
    /// how the flight path turns (rad/s)
    turn: Vec3,
    /// top speed of what is flown, worked out once: (class, thrust, mass, drag)
    figures: Option<([f32; 4], f32)>,
}

/// Ground or water to run into at a point.
fn ground(p: Vec3, terr: &Terrain, water: &[WaterRect]) -> f32 {
    let g = if voxel::active() {
        if voxel::is_solid(p) { terr.height(p.x, p.z) } else { terr.floor(p) }
    } else {
        terr.under(p)
    };
    water_surface(water, p).map_or(g, |w| w.max(g))
}

/// The flight path of the next seconds: the present turn goes on for a
/// moment, then straight ahead.
fn look_ahead(d: &Drone, turn: Vec3, belly: f32, vs: f32, terr: &Terrain, water: &[WaterRect]) -> Option<Impact> {
    const DT: f32 = 0.15;
    let speed = d.vel.length();
    if speed < 3.0 {
        return None;
    }
    let bend = Quat::from_scaled_axis(turn * DT);
    let (mut p, mut v) = (d.pos, d.vel);
    let mut above = p.y - belly - ground(p, terr, water);
    for k in 0..16 {
        if k < 5 {
            // nosing over is over in a moment, only pulling up is believed
            let to = bend * v;
            v = Vec3::new(to.x, to.y.max(v.y), to.z);
        }
        p += v * DT;
        let h = p.y - belly - ground(p, terr, water);
        if h < 0.0 {
            // how fast it closes in, as an angle between path and ground
            let rate = (above - h) / DT;
            let angle = rate.atan2(v.x.hypot(v.z));
            let g = (0.8 * (speed / vs).powi(2)).clamp(1.4, 4.0);
            return Some(Impact {
                t: (k as f32 + above.max(0.0) / (above.max(0.0) - h)) * DT,
                into: speed * angle.sin(),
                bend: angle * speed / (G * (g - 1.0)),
                rising: rate > -2.0 * v.y,
            });
        }
        above = h;
    }
    None
}

/// What of the game around the aircraft matters to the alarms.
pub struct Around<'a> {
    pub live: bool,
    pub course: bool,
    pub autopilot: bool,
    pub terr: &'a Terrain,
    pub water: &'a [WaterRect],
}

impl Watch {
    pub fn see(&mut self, d: &Drone, spec: &DroneSpec, a: &Around, dt: f32) -> Flight {
        let step = d.pos - self.pos;
        let moved = d.class != self.class || step.length() > 3.0 + 120.0 * dt;
        let live = a.live && is_wing(d.class) && d.armed && !d.on_pad && !d.finished && d.crash_t <= 0.0;
        if dt > 0.0 {
            let v2 = d.vel.length_squared().max(1.0);
            let now = if moved { Vec3::ZERO } else { self.vel.cross(d.vel) / (v2 * dt) };
            self.turn += (now.clamp_length_max(6.0) - self.turn) * (dt / 0.1).min(1.0);
        }
        (self.pos, self.vel, self.class) = (d.pos, d.vel, d.class);
        if !live {
            self.turn = Vec3::ZERO;
            return Flight { soc: d.soc, damaged: d.damaged, moved, ..Flight::default() };
        }
        let key = [d.class as f32, spec.max_thrust, spec.mass, spec.drag];
        let top = match self.figures {
            Some((k, top)) if k == key => top,
            _ => {
                let top = wing::figures(d.class, spec).top;
                self.figures = Some((key, top));
                top
            }
        };
        let (s, belly) = (wing::wing(d.class), wing::size(d.class).belly);
        let vs = d.wing.vs.max(4.0);
        let right = d.rot * Vec3::X;
        Flight {
            live,
            down: d.wing.phase != wing::Phase::Air || d.wing.ground,
            moved,
            stall: wing::stall_warning(d),
            air: d.wing.air,
            vs,
            top,
            climb: d.vel.y,
            alt: d.pos.y,
            height: d.pos.y - belly - ground(d.pos, a.terr, a.water),
            land_v: s.land_v,
            impact: look_ahead(d, self.turn, belly, vs, a.terr, a.water),
            // straight up or down there is no bank to speak of
            bank: if d.fwd().y.abs() > 0.85 { 0.0 } else { right.y.atan2(d.up().y).abs() },
            roll_rate: d.wing.w.z.abs(),
            pitch_rate: d.wing.w.x.abs(),
            thr: d.thr_cmd,
            course: a.course,
            autopilot: a.autopilot,
            damaged: d.damaged,
            soc: d.soc,
        }
    }
}

/// The alarms with their loudspeaker.
#[derive(Default)]
pub struct Alarms {
    watch: Watch,
    monitor: Monitor,
    sounds: [[Option<Sound>; 16]; 2],
    /// what the mixer plays: (set, slot, volume)
    playing: Option<(usize, usize, f32)>,
    /// seconds of a sample in the menu still to come
    sample: f32,
    heard: Option<Alarm>,
}

impl Alarms {
    pub async fn load() -> Alarms {
        let mut sounds: [[Option<Sound>; 16]; 2] = Default::default();
        for (set, files) in sounds.iter_mut().zip(&FILES) {
            for i in 0..files.len() {
                let same = files[..i].iter().position(|f| f.0 == files[i].0);
                set[i] = match same {
                    Some(k) => set[k].clone(),
                    None => macroquad::audio::load_sound(&format!("assets/alarms/{}.wav", files[i].0)).await.ok(),
                };
            }
        }
        eprintln!("alarms: {} sounds loaded", sounds.iter().flatten().flatten().count());
        Alarms { sounds, ..Alarms::default() }
    }

    /// Quiet now, whatever was going on.
    pub fn stop(&mut self) {
        self.monitor.hush();
        self.sample = 0.0;
        self.heard = None;
        self.silence();
    }

    fn silence(&mut self) {
        if let Some(s) = self.playing.take().and_then(|(set, i, _)| self.sounds[set][i].as_ref()) {
            stop_sound(s);
        }
    }

    fn play(&mut self, set: usize, a: Alarm, looped: bool, volume: f32) {
        self.silence();
        self.playing = Some((set - 1, a.slot(), volume));
        if let Some(s) = &self.sounds[set - 1][a.slot()] {
            play_sound(s, PlaySoundParams { looped, volume });
        }
    }

    /// Let the pilot hear a set in the menu.
    pub fn preview(&mut self, set: usize, volume: f32) {
        self.stop();
        if set > 0 && volume > 0.0 {
            let a = if set == AIRBUS { Stall } else { PullUp };
            self.play(set, a, false, volume);
            self.sample = FILES[set - 1][a.slot()].1;
        }
    }

    /// One frame. `menu`: a sample may go on.
    pub fn step(&mut self, d: &Drone, spec: &DroneSpec, around: &Around, set: usize, volume: f32, menu: bool, dt: f32) {
        let f = self.watch.see(d, spec, around, dt);
        let (now, start) = self.monitor.step(&f, set, dt);
        self.sample = if menu { self.sample - dt } else { 0.0 };
        if start || now != self.heard {
            match now {
                Some(a) => eprintln!("alarm: {}", a.name()),
                None => eprintln!("alarm: -"),
            }
        }
        if let Some(a) = now.filter(|_| start) {
            self.play(set, a, a.looped(), volume);
        } else if now.is_none() && self.sample <= 0.0 {
            self.silence();
        }
        self.heard = now;
        if let Some((s, i, v)) = &mut self.playing {
            if *v != volume {
                *v = volume;
                if let Some(s) = &self.sounds[*s][*i] {
                    set_sound_volume(s, volume);
                }
            }
        }
    }

    /// The warning for the middle of the display; a stall has its own.
    pub fn text(&self) -> &'static str {
        match self.heard {
            Some(PullUp) => "P U L L  U P",
            Some(Ground) => "T E R R A I N",
            Some(SinkRate) => "S I N K  R A T E",
            Some(Overspeed) => "O V E R S P E E D",
            Some(BankAngle) => "B A N K  A N G L E",
            _ => "",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wing::tests::{bump_world, eff, flat, flying, step, world};

    const DT: f32 = 1.0 / 60.0;
    const CLASSES: std::ops::Range<usize> = FIRST_WING..DRONE_SPECS.len();

    /// The game's part around the decisions, without a loudspeaker.
    #[derive(Default)]
    struct Cockpit {
        watch: Watch,
        monitor: Monitor,
        now: Option<Alarm>,
        /// what started when
        log: Vec<(f32, Alarm)>,
        t: f32,
    }

    impl Cockpit {
        fn frame(&mut self, d: &Drone, a: &Around, set: usize, dt: f32) -> Option<Alarm> {
            self.t += dt;
            let f = self.watch.see(d, &eff(d.class), a, dt);
            let (now, start) = self.monitor.step(&f, set, dt);
            self.now = now;
            if start {
                self.log.push((self.t, now.unwrap()));
            }
            now
        }
        fn count(&self, a: Alarm) -> usize {
            self.log.iter().filter(|l| l.1 == a).count()
        }
        fn names(&self) -> Vec<&'static str> {
            self.log.iter().map(|l| l.1.name()).collect()
        }
    }

    fn free(terr: &Terrain) -> Around<'_> {
        Around { live: true, course: false, autopilot: false, terr, water: &[] }
    }

    /// The demo pilot on a course; (time flown, gates, crashes, cockpit).
    fn lap(name: &str, course: &str, c: usize, set: usize, cap: f32) -> (f32, usize, u32, Cockpit) {
        let (_, mut gates, t, lm, structs, mut obs) = world(name, course);
        let wt = water_rects(&lm);
        let mut d = Drone::new();
        d.class = c;
        d.acro = false;
        place_on_pad(&mut d, &t);
        let (mut time, mut cp) = (-0.5, Cockpit::default());
        while time < cap && !d.finished {
            wing::prepare(&mut d, &wing::Scene { gates: &gates, terr: &t, landmarks: &lm, structs: &structs, obstacles: &obs });
            d.on_pad = time < 0.0;
            let cmd = if d.on_pad { [0.0; 4] } else { wing::demo(&mut d, &gates, &t) };
            d.gust = gust_accel(time.max(0.0), 1.0, 1.0, 5.0);
            step(&mut d, DT, cmd, &mut gates, &t, 1.0);
            d.racing |= d.next > 0;
            if nature::in_water(&wt, d.pos) {
                d.drown();
            }
            if solid::active() {
                d.collide_blocks(Vec3::ZERO, 1.0);
            }
            bump_world(&mut d, &lm, &structs, &mut obs);
            let said = cp.log.len();
            if d.ev_crash && std::env::var_os("ALARM_LOG").is_some() {
                println!("  {time:5.1} -- crash");
            }
            d.ev_crash = false;
            cp.frame(&d, &Around { live: !d.on_pad, course: d.next < gates.len(), autopilot: false, terr: &t, water: &wt }, set, DT);
            if cp.log.len() > said && std::env::var_os("ALARM_LOG").is_some() {
                let f = cp.watch.see(&d, &eff(c), &Around { live: true, course: true, autopilot: false, terr: &t, water: &wt }, 0.0);
                println!("  {time:5.1} {:?} v {:.1} vs {:.1} h {:.1} climb {:.1} bank {:.1} {:?}", cp.now.unwrap(), f.air, f.vs, f.height, f.climb, f.bank, f.impact);
            }
            time += DT;
        }
        (time, d.next, d.crashes, cp)
    }

    #[test]
    #[ignore]
    fn lap_table() {
        let ws: Vec<WorldEntry> = serde_json::from_str(WORLDS_JSON).unwrap();
        for w in &ws {
            let Some(course) = course_list(w).into_iter().find(|c| c != "FREESTYLE") else { continue };
            for c in CLASSES {
                let (t, gates, crashes, cp) = lap(&w.world, &course, c, DEFAULT, 120.0);
                let mut n = std::collections::BTreeMap::new();
                cp.log.iter().for_each(|l| *n.entry(l.1).or_insert(0) += 1);
                println!("{}/{course} class {c}: {t:.0} s, {gates} gates, {crashes} crashes, {:.1} alarms a minute {n:?}", w.world, cp.log.len() as f32 / t * 60.0);
            }
        }
    }

    /// Courses the demo pilot flies without trouble.
    const OPEN: [(&str, &str); 6] = [
        ("QuarryValley", "StarterSlope"),
        ("DesertLostTemple", "EasySpeedTest"),
        ("WinterMood", "ArcticRun"),
        ("AlpineRide", "StartingLine"),
        ("RudersdorfWorks", "Rudersdorf_QuarryDive"),
        ("Etretat", "Etretat_Arches"),
    ];

    #[test]
    #[ignore]
    fn open_table() {
        for (w, course) in OPEN {
            for c in CLASSES {
                println!("{w}/{course} class {c}");
                let (t, gates, crashes, cp) = lap(w, course, c, DEFAULT, 120.0);
                println!("{w}/{course} class {c}: {t:.0} s, {gates} gates, {crashes} crashes, {:.1} a minute", cp.log.len() as f32 / t * 60.0);
            }
        }
    }

    #[test]
    fn normal_laps_are_quiet() {
        for (w, course) in &OPEN[..4] {
            for c in CLASSES {
                let (t, gates, crashes, cp) = lap(w, course, c, DEFAULT, 90.0);
                let (n, a_minute) = (cp.log.len(), cp.log.len() as f32 / t * 60.0);
                println!("{w}/{course} class {c}: {gates} gates in {t:.0} s, {crashes} crashes, {a_minute:.1} alarms a minute {:?}", cp.names());
                assert!(gates > 4 && n <= 2, "{w}/{course} class {c}: {:?}", cp.names());
                assert!(cp.log.iter().all(|l| matches!(l.1, Ground | SinkRate | PullUp | Overspeed | Master)), "{:?}", cp.names());
            }
        }
    }

    /// `secs` of flight with sticks from the pilot, over flat ground.
    fn fly(mut d: Drone, t: &Terrain, secs: f32, set: usize, mut pilot: impl FnMut(f32, &Drone) -> [f32; 4]) -> (Drone, Cockpit) {
        let mut cp = Cockpit::default();
        while cp.t < secs && d.crash_t <= 0.0 {
            let cmd = pilot(cp.t, &d);
            step(&mut d, DT, cmd, &mut [], t, 0.0);
            cp.frame(&d, &free(t), set, DT);
        }
        (d, cp)
    }

    #[test]
    fn quiet_in_cruise_at_full_throttle_and_in_aerobatics() {
        let t = flat();
        for c in CLASSES {
            let v = wing::figures(c, &eff(c)).cruise;
            for low in [150.0, 2.0] {
                for thr in [0.6, 1.0] {
                    let mut d = flying(c, v);
                    d.acro = false;
                    d.pos.y = low;
                    let hold = move |_: f32, d: &Drone| [((low - d.pos.y) * 0.3 - d.vel.y * 0.2).clamp(-0.6, 0.6), 0.0, 0.0, thr];
                    let (_, cp) = fly(d, &t, 20.0, DEFAULT, hold);
                    assert!(cp.t > 19.9 && cp.log.is_empty(), "{c} at {low} m, throttle {thr}: {:?} after {:.1} s", cp.names(), cp.t);
                }
            }
            // rolls, and loops as tight as the wing carries
            for sticks in [[0.0, 0.6, 0.0, 0.9], [0.0, -1.0, 0.0, 0.9], [0.3, 0.0, 0.0, 1.0]] {
                let mut d = flying(c, v * 1.2);
                d.acro = true;
                // (rolling on for longer ends in the ground)
                let (d, cp) = fly(d, &t, 4.0, DEFAULT, |_, _| sticks);
                assert!(d.pos.y > 60.0, "{c}: {} m", d.pos.y);
                assert_eq!(cp.count(BankAngle) + cp.count(PullUp) + cp.count(SinkRate), 0, "{c} {sticks:?}: {:?}", cp.names());
            }
        }
    }

    #[test]
    fn quiet_launch() {
        let t = flat();
        for c in CLASSES {
            let mut d = Drone::new();
            d.class = c;
            d.acro = false;
            d.on_pad = false;
            d.pos = Vec3::new(0.0, 0.3, 0.0);
            let mut cp = Cockpit::default();
            for i in 0..60 * 9 {
                wing::prepare(&mut d, &wing::Scene { gates: &[], terr: &t, landmarks: &[], structs: &[], obstacles: &[] });
                step(&mut d, DT, [0.4, 0.0, 0.0, if i > 60 { 0.8 } else { 0.0 }], &mut [], &t, 1.0);
                cp.frame(&d, &free(&t), DEFAULT, DT);
            }
            assert!(d.pos.y > 8.0 && cp.log.is_empty(), "{c}: {:?} at {} m", cp.names(), d.pos.y);
        }
    }

    #[test]
    fn a_gentle_landing_has_only_its_calls() {
        let t = flat();
        for c in CLASSES {
            for set in [1, AIRBUS] {
                let mut d = flying(c, wing::figures(c, &eff(c)).stall * 1.45);
                d.acro = false;
                d.pos.y = 9.0;
                // 1.3 m/s down with the throttle shut or a little open
                let thr = if c % 2 == 0 { 0.0 } else { 0.2 };
                let (d, cp) = fly(d, &t, 25.0, set, |_, d| {
                    let want = if d.pos.y > 1.0 { -1.3 } else { -0.5 };
                    [((want - d.vel.y) * 0.25 + if d.pos.y > 1.0 { -0.05 } else { 0.1 }).clamp(-0.6, 0.5), 0.0, 0.0, if d.pos.y > 1.5 { thr } else { 0.0 }]
                });
                let calls = cp.log.iter().filter(|l| matches!(l.1, Call(_))).count();
                println!("{c} {}: {:?}", SETS[set], cp.names());
                assert_eq!(d.crashes, 0);
                assert!(calls >= 4 && cp.log.iter().all(|l| matches!(l.1, Call(_) | Retard)), "{c}: {:?}", cp.names());
                assert_eq!(cp.count(Retard) > 0, set == AIRBUS, "{c}: {:?}", cp.names());
                assert!(cp.log.windows(2).all(|w| w[0].1 < w[1].1 || w[0].1 == Retard || w[1].1 == Retard), "{c}: {:?}", cp.names());
                assert!(cp.now.is_none(), "quiet on the ground");
            }
        }
    }

    #[test]
    fn a_stall_sounds_and_stops_with_it() {
        let t = flat();
        for c in CLASSES {
            let (_, cp) = fly(flying(c, wing::figures(c, &eff(c)).stall * 1.4), &t, 12.0, DEFAULT, |s, _| if s < 6.0 { [0.6, 0.0, 0.0, 0.0] } else { [0.0, 0.0, 0.0, 0.7] });
            assert!(cp.log.first().is_some_and(|l| l.1 == Stall && l.0 < 6.0), "{c}: {:?}", cp.log);
            assert!(cp.now != Some(Stall), "{c}: goes on");
        }
    }

    #[test]
    fn a_dive_at_the_ground_and_a_hillside_ahead() {
        let t = flat();
        for c in CLASSES {
            let v = wing::figures(c, &eff(c)).cruise;
            let mut d = flying(c, v);
            d.acro = false;
            d.pos.y = 40.0;
            let (d, cp) = fly(d, &t, 20.0, DEFAULT, |_, _| [-0.9, 0.0, 0.0, 0.5]);
            assert_eq!(d.crashes, 1);
            let at = |a: Alarm| cp.log.iter().find(|l| l.1 == a).map(|l| cp.t - l.0);
            let (sink, pull) = (at(SinkRate).unwrap(), at(PullUp).unwrap());
            assert!(sink > pull && pull > 0.3 && sink < 2.0, "{c}: {sink:.2} and {pull:.2} s before the impact");

            // level at a slope of 45 degrees that begins 60 m ahead
            let (n, cell) = (161, 2000.0 / 160.0);
            let hill = Terrain { h: (0..n * n).map(|i| (-60.0 - (-1430.0 + (i / n) as f32 * cell)).clamp(0.0, 80.0)).collect() };
            let mut d = flying(c, v);
            d.acro = false;
            d.pos.y = 20.0;
            let (d, cp) = fly(d, &hill, 20.0, AIRBUS, |_, d| [((20.0 - d.pos.y) * 0.3 - d.vel.y * 0.2).clamp(-0.6, 0.6), 0.0, 0.0, 0.6]);
            assert_eq!(d.crashes, 1);
            assert_eq!(cp.log.first().map(|l| l.1), Some(Ground), "{c}: {:?}", cp.names());
            assert!(cp.count(PullUp) > 0 && cp.count(SinkRate) == 0, "{c}: {:?}", cp.names());
        }
    }

    #[test]
    fn too_fast_only_in_a_dive() {
        let t = flat();
        for c in CLASSES {
            let mut d = flying(c, wing::figures(c, &eff(c)).cruise);
            d.acro = false;
            d.pos.y = 600.0;
            let mut clear = Terrain { h: vec![450.0; t.h.len()] };
            clear.h[0] = 0.0;
            // a ceiling 220 m above the ground, so the dive starts there
            let (_, cp) = fly(d, &clear, 7.0, DEFAULT, |s, _| [if s < 5.0 { -1.0 } else { 0.8 }, 0.0, 0.0, 1.0]);
            assert!(cp.count(Overspeed) >= 1, "{c}: {:?}, {:.1} m/s", cp.names(), cp.watch.vel.length());
        }
    }

    /// Cruise well above the ground, to be changed by the tests below.
    fn cruise() -> Flight {
        Flight { live: true, air: 14.0, vs: 8.0, top: 25.0, alt: 30.0, height: 30.0, land_v: 4.0, thr: 0.6, soc: 0.8, ..Flight::default() }
    }

    fn run(m: &mut Monitor, f: &Flight, set: usize, secs: f32) -> Vec<Alarm> {
        (0..(secs / DT).round() as usize).filter_map(|_| Some(m.step(f, set, DT)).filter(|s| s.1).and_then(|s| s.0)).collect()
    }

    fn aloft(set: usize) -> Monitor {
        let mut m = Monitor::default();
        assert!(run(&mut m, &cruise(), set, 3.0).is_empty());
        m
    }

    #[test]
    fn every_alarm_has_its_situation() {
        let hit = |t: f32, rising: bool| Some(Impact { t, into: 9.0, bend: 0.4, rising });
        for set in [1, AIRBUS] {
            let cases = [
                (Flight { stall: true, ..cruise() }, Stall),
                (Flight { impact: hit(0.4, false), ..cruise() }, PullUp),
                (Flight { impact: hit(0.8, true), ..cruise() }, Ground),
                (Flight { impact: hit(0.8, false), ..cruise() }, SinkRate),
                (Flight { air: 30.0, ..cruise() }, Overspeed),
                (Flight { soc: 0.0, ..cruise() }, Master),
                (Flight { damaged: true, ..cruise() }, Master),
                (Flight { bank: 1.5, climb: -3.0, ..cruise() }, BankAngle),
                (Flight { soc: 0.1, ..cruise() }, Caution),
            ];
            for (f, a) in cases {
                let mut m = aloft(set);
                let first = run(&mut m, &f, set, 2.0);
                assert_eq!(first.first(), Some(&a), "{f:?}");
                // gone with its reason, at the latest at the end of the word
                run(&mut m, &Flight { soc: f.soc.max(0.01), damaged: f.damaged, ..cruise() }, set, 3.5);
                assert_eq!(m.now, None, "{a:?} goes on");
            }
            // the autopilot lets go
            let mut m = aloft(set);
            run(&mut m, &Flight { autopilot: true, ..cruise() }, set, 1.0);
            assert_eq!(run(&mut m, &cruise(), set, 5.0), [ApOff]);
            // sinking back after the launch
            let mut m = Monitor::default();
            run(&mut m, &Flight { down: true, alt: 0.0, height: 0.0, ..cruise() }, set, 1.0);
            run(&mut m, &Flight { alt: 5.0, height: 5.0, climb: 2.0, ..cruise() }, set, 1.5);
            assert_eq!(run(&mut m, &Flight { alt: 2.5, height: 2.5, climb: -1.5, ..cruise() }, set, 1.0), [DontSink]);
        }
    }

    #[test]
    fn harmless_things_stay_harmless() {
        let quiet = [
            // a touchdown it survives is no reason to pull up
            Flight { impact: Some(Impact { t: 0.2, into: 3.0, bend: 0.1, rising: false }), height: 0.8, ..cruise() },
            // knife edge in a pylon turn, a roll, level
            Flight { bank: 1.4, climb: -2.0, pitch_rate: 2.0, ..cruise() },
            Flight { bank: 1.6, climb: -2.0, roll_rate: 5.0, ..cruise() },
            Flight { bank: 1.4, climb: 0.0, ..cruise() },
            // low and slow between gates is not an approach
            Flight { height: 1.5, climb: -0.6, thr: 0.2, air: 11.0, course: true, ..cruise() },
            Flight { height: 0.3, stall: true, climb: -0.6, course: true, ..cruise() },
        ];
        for f in quiet {
            assert!(run(&mut aloft(DEFAULT), &f, DEFAULT, 5.0).is_empty(), "{f:?}");
        }
    }

    #[test]
    fn the_more_urgent_one_cuts_in() {
        let all = Flight {
            stall: true,
            impact: Some(Impact { t: 0.4, into: 9.0, bend: 0.4, rising: true }),
            air: 30.0,
            soc: 0.0,
            damaged: true,
            bank: 1.5,
            climb: -3.0,
            ..cruise()
        };
        let mut m = aloft(DEFAULT);
        run(&mut m, &all, DEFAULT, 2.0);
        assert_eq!(m.now.map(|n| n.0), Some(Stall));
        let mut f = Flight { stall: false, ..all };
        for (next, then) in [
            (PullUp, Flight { impact: Some(Impact { t: 0.8, into: 9.0, bend: 0.4, rising: true }), ..f }),
            (Overspeed, Flight { air: 14.0, impact: None, ..f }),
        ] {
            run(&mut m, &f, DEFAULT, 1.0);
            assert_eq!(m.now.map(|n| n.0), Some(next));
            f = then;
            run(&mut m, &f, DEFAULT, 1.2);
        }
        // a mild word gives way in the middle of it
        let mut m = aloft(DEFAULT);
        run(&mut m, &Flight { bank: 1.5, climb: -3.0, ..cruise() }, DEFAULT, 1.0);
        assert_eq!(m.now.map(|n| n.0), Some(BankAngle));
        run(&mut m, &Flight { stall: true, bank: 1.5, climb: -3.0, ..cruise() }, DEFAULT, 0.2);
        assert_eq!(m.now.map(|n| n.0), Some(Stall));
    }

    #[test]
    fn nothing_nags() {
        let n = |f: Flight, secs: f32| run(&mut aloft(DEFAULT), &f, DEFAULT, secs).len();
        assert_eq!(n(Flight { soc: 0.1, ..cruise() }, 120.0), 1);
        assert_eq!(n(Flight { damaged: true, ..cruise() }, 120.0), 1);
        assert!(n(Flight { soc: 0.0, ..cruise() }, 60.0) <= 3);
        assert!(n(Flight { bank: 1.5, climb: -3.0, ..cruise() }, 60.0) <= 10);
        let near = Flight { impact: Some(Impact { t: 0.8, into: 9.0, bend: 0.4, rising: false }), ..cruise() };
        assert!(n(near, 20.0) <= 6);
        // flickering at the threshold
        let mut m = aloft(DEFAULT);
        let starts: usize = (0..600).map(|i| run(&mut m, &Flight { stall: i % 3 == 0, ..cruise() }, DEFAULT, DT).len()).sum();
        assert_eq!(starts, 0);
        // damage and a low battery are not told again after a crash
        let f = Flight { soc: 0.1, damaged: true, ..cruise() };
        let mut m = aloft(DEFAULT);
        run(&mut m, &f, DEFAULT, 10.0);
        run(&mut m, &Flight { live: false, ..f }, DEFAULT, 1.0);
        assert!(run(&mut m, &f, DEFAULT, 10.0).is_empty());
    }

    #[test]
    fn every_change_of_state_silences_it_at_once() {
        let t = flat();
        let spec = eff(FIRST_WING);
        let sound = |d: &Drone, set: usize| {
            let mut a = Alarms::default();
            for _ in 0..30 {
                a.step(d, &spec, &free(&t), set, 0.5, false, DT);
            }
            assert_eq!(a.playing.map(|p| p.1), Some(0), "the stall goes on");
            a
        };
        let stalled = || {
            let mut d = flying(FIRST_WING, 9.0);
            d.wing.alpha = 1.0;
            d.soc = 0.5;
            d
        };
        let d = stalled();
        assert!(wing::stall_warning(&d));
        for set in [1, AIRBUS] {
            let states: [(&str, fn(&mut Drone)); 7] = [
                ("crash", |d| d.crash(9.0, Vec3::Y)),
                ("disarmed", |d| d.armed = false),
                ("on the pad", |d| d.on_pad = true),
                ("finished", |d| d.finished = true),
                ("restart", |d| *d = Drone::new()),
                ("a quad", |d| d.class = 5),
                ("another plane", |d| d.class = FIRST_WING + 2),
            ];
            for (what, change) in states {
                let (mut a, mut d) = (sound(&d, set), stalled());
                change(&mut d);
                a.step(&d, &spec, &free(&t), set, 0.5, false, DT);
                assert!(a.playing.is_none() && a.text().is_empty(), "{what}");
            }
            // put somewhere else in the same moment
            let (mut a, mut far) = (sound(&d, set), stalled());
            far.pos.x += 50.0;
            a.step(&far, &spec, &free(&t), set, 0.5, false, DT);
            assert!(a.playing.is_none());
            // menu, pause, photo, countdown, spectating
            let mut a = sound(&d, set);
            a.step(&d, &spec, &Around { live: false, ..free(&t) }, set, 0.5, true, DT);
            assert!(a.playing.is_none());
            // switched off, and before a world loads
            let mut a = sound(&d, set);
            a.step(&d, &spec, &free(&t), 0, 0.5, false, DT);
            assert!(a.playing.is_none());
            let mut a = sound(&d, set);
            a.stop();
            assert!(a.playing.is_none());
        }
    }

    #[test]
    fn a_sample_in_the_menu_ends_by_itself_or_with_the_menu() {
        let t = flat();
        let (d, spec) = (Drone::new(), eff(FIRST_WING));
        let idle = Around { live: false, ..free(&t) };
        for set in [1, AIRBUS] {
            let mut a = Alarms::default();
            a.preview(set, 0.5);
            a.step(&d, &spec, &idle, set, 0.5, true, DT);
            assert!(a.playing.is_some());
            for _ in 0..130 {
                a.step(&d, &spec, &idle, set, 0.5, true, DT);
            }
            assert!(a.playing.is_none());
            a.preview(set, 0.5);
            a.step(&d, &spec, &idle, set, 0.5, false, DT);
            assert!(a.playing.is_none());
            a.preview(0, 0.5);
            assert!(a.playing.is_none());
        }
    }

    #[test]
    fn options_are_saved_and_older_files_load() {
        let o = Opts { alarms: AIRBUS, vol_alarms: 2, ..opts_defaults() };
        let js = serde_json::to_string(&o).unwrap();
        assert_eq!(serde_json::from_str::<Opts>(&js).unwrap(), o);
        // from before the alarms
        let mut v = serde_json::to_value(&o).unwrap();
        v.as_object_mut().unwrap().remove("alarms");
        v.as_object_mut().unwrap().remove("vol_alarms");
        let (old, added) = migrate_opts(&mut v).unwrap();
        assert_eq!(added, ["alarms", "vol_alarms"]);
        assert_eq!(old, Opts { alarms: DEFAULT, vol_alarms: default_vol_full(), ..o });
        assert_eq!(SETS[DEFAULT], "BOEING");
    }

    #[test]
    fn the_sounds_are_there_small_and_clean() {
        let mut total = 0;
        for (name, secs) in FILES.iter().flatten() {
            let b = std::fs::read(format!("assets/alarms/{name}.wav")).unwrap();
            assert_eq!((&b[20..24], u32::from_le_bytes(b[24..28].try_into().unwrap()), b[34]), (&[1u8, 0, 1, 0][..], 22050, 16), "{name}");
            let x: Vec<i32> = b[44..].chunks_exact(2).map(|s| i16::from_le_bytes([s[0], s[1]]) as i32).collect();
            assert!((x.len() as f32 / 22050.0 - secs).abs() < 0.002, "{name}: {} s", x.len() as f32 / 22050.0);
            let peak = x.iter().map(|v| v.abs()).max().unwrap();
            assert!((6000..32000).contains(&peak), "{name}: {peak}");
            // no click where a loop starts again
            let step = x.windows(2).map(|w| (w[1] - w[0]).abs()).max().unwrap();
            assert!((x[0] - x[x.len() - 1]).abs() <= step, "{name}");
        }
        for f in std::fs::read_dir("assets/alarms").unwrap() {
            let f = f.unwrap();
            total += f.metadata().unwrap().len();
            let name = f.file_name().into_string().unwrap();
            assert!(FILES.iter().flatten().any(|n| name == format!("{}.wav", n.0)), "{name} is not used");
        }
        assert!(total < 1_200_000, "{total}");
    }

    /// `cargo test --release alarm_cost -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn alarm_cost() {
        for name in ["QuarryValley", "BlockWorld", "Petra"] {
            let (_, _, t, lm, _, _) = world(name, "FREESTYLE");
            let wt = water_rects(&lm);
            let mut d = flying(FIRST_WING, 15.0);
            d.pos = active_pad().0 + Vec3::Y * 40.0;
            let mut a = Alarms::default();
            let spec = eff(FIRST_WING);
            let start = std::time::Instant::now();
            for i in 0..100_000 {
                d.pos.x += if i % 200 < 100 { 0.25 } else { -0.25 };
                a.step(&d, &spec, &Around { water: &wt, ..free(&t) }, 1, 0.5, false, DT);
            }
            println!("{name}: {:.2} us a frame", start.elapsed().as_secs_f32() * 10.0);
        }
    }
}
