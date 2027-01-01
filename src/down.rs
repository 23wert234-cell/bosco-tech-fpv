//! After a crash (OPTIONS > FLIGHT & CRASHES > AFTER A CRASH). REAL: a quad stays
//! where it came to rest. The motors are off until the throttle is down, then
//! the pilot turns it over (turtle mode, motors.rs) and takes off again, or
//! holds a button and starts anew at the pad for the usual 2 s and the time
//! for the way that saves, so that it never pays. Aeroplanes
//! can't take off from a wreck and always go back to the launch. QUICK, and
//! every fight: back in the air at the last gate (`Drone::respawn`). Races
//! online are REAL for everybody. A light crash holds nobody up (`is_light`).
use super::*;

pub const NAMES: [&str; 2] = ["REAL", "QUICK"];
/// how long the button for the way back is held, and the sticks, s
const HOLD: f32 = 0.8;
const HOLD_STICKS: f32 = 1.5;
/// a wreck that is still falling or sliding after that long is left to the
/// pilot, s
const LONGEST: f32 = 8.0;
/// trying for so long without moving means it is stuck, s
const STUCK: f32 = 3.0;
/// and for so long without flying, wherever it hops to, s
const HOPELESS: f32 = 8.0;
/// under the ground for so long: it won't come out again, s
const BURIED: f32 = 1.0;
/// What the way back to the pad saves is added at this speed, m/s. The slower,
/// the more: it has to be one that hardly any pilot stays below, or he gains by
/// it. The bronze times of the challenges mean 10 m/s from gate to gate for the
/// middle one of the courses (`medal_speeds`, down_tests.rs). Below that by a
/// fifth, and the 2 s and the crash itself make up for the slower ones.
pub const PACE: f32 = 8.0;
/// more isn't counted by the server, ms (server/src/room.rs, `on_gate`)
const MOST: u32 = 600_000;
/// how long the price stands on the screen afterwards, s
const TOLD: f32 = 4.0;
/// having got this far from where it lay means it flies, m
const AWAY: f32 = 1.0;
/// closer to the pad than this it is there already, m
const AT_PAD: f32 = 3.0;

/// Does a crash in this game mean REAL? `online`: the mode of a server's game.
/// A fight goes on at once, a race is the same for everybody, and the autopilot
/// of the demo can't turn a quad over.
pub fn is_real(choice: usize, online: Option<u8>, demo: bool) -> bool {
    !demo && match online {
        None | Some(1) => choice == 0,
        Some(0) => true,
        _ => false,
    }
}

/// The choice in the options.
pub fn row(choice: usize) -> String {
    format!("{}{}", NAMES[choice], if choice == 0 { "" } else { " (REAL IN ONLINE RACES)" })
}

pub fn secs(ms: u32) -> String {
    if ms % 1000 == 0 { format!("+{} s", ms / 1000) } else { format!("+{:.1} s", ms as f32 / 1000.0) }
}

/// After so many light crashes, each less than this after the one before, s,
/// the next is one like any other: it hangs somewhere.
const LIGHT_ROW: u32 = 2;
const LIGHT_GAP: f32 = 4.0;
/// what hits again within this time is still the same one, s
const SAME: f32 = 0.3;

/// Light crashes hold nobody up: below HARD_CRASH_V, where the props crack. Not
/// in fights and mini games, which count them, nor for the demo.
pub fn may_be_light(online: Option<u8>, demo: bool) -> bool {
    !demo && matches!(online, None | Some(0) | Some(1))
}

/// The light crashes of late.
#[derive(Clone, Copy, Debug, Default)]
pub struct Light {
    /// they are allowed (`may_be_light`)
    pub on: bool,
    /// how many in all, for who has to tell of them
    pub all: u32,
    /// one with QUICK, which is put back at the gate in this very moment
    pub back: bool,
    row: u32,
    ago: f32,
}

/// What a quad remembers of having crashed.
#[derive(Clone, Copy, Debug, Default)]
pub struct Down {
    /// it crashed, or lies on its back, and hasn't flown since
    pub on: bool,
    /// the motors stay off until the throttle has been down
    pub lock: bool,
    /// where it lies
    rest: Vec3,
    /// how long the wreck has been on its way beyond the usual time, s
    late: f32,
    /// where the pilot tries to get away, whether it lay on its back and has
    /// been turned over there, and for how long it has been tried
    try_at: Vec3,
    over: bool,
    turned: bool,
    tried: f32,
    /// the same since it came down
    all: f32,
    /// where it crashed, how many times in a row
    pub fell: (Vec3, u32),
    /// how long it has been under the ground, pushed there by a building
    pub deep: f32,
    /// place and attitude it has kept with the motors off, for how long
    still: (Vec3, Quat, f32),
}

impl Drone {
    /// Is this crash only a light one? REAL: a harder bump, the pilot keeps
    /// the drone. QUICK: at once back at the last gate; the time the crash
    /// would have taken goes onto the clock (`respawn`), so it costs the same.
    pub fn is_light(&mut self, impact: f32, n: Vec3) -> bool {
        if !self.light.on || impact >= HARD_CRASH_V || is_wing(self.class) || !self.armed || self.soc <= 0.0 || self.on_pad || self.finished || self.down.deep > 0.0 {
            return false;
        }
        let l = &mut self.light;
        self.ev_bump = true;
        if l.row > 0 && l.ago < SAME {
            return true;
        }
        if l.ago > LIGHT_GAP {
            l.row = 0;
        }
        if l.row >= LIGHT_ROW {
            (l.row, self.ev_bump) = (0, false);
            return false;
        }
        (l.row, l.ago, l.all) = (l.row + 1, 0.0, l.all + 1);
        self.crashes += !(self.real && self.down.on) as u32;
        self.ev_pan = self.pan_from_normal(n);
        self.ev_light = true;
        if !self.real {
            (self.light.back, self.crash_t) = (true, 1e-3);
        }
        eprintln!("light crash at {:.1},{:.1},{:.1}: {impact:.1} m/s", self.pos.x, self.pos.y, self.pos.z);
        true
    }

    /// A crash has just begun.
    pub fn go_down(&mut self) {
        if self.real {
            // under a low roof every try ends with another crash
            let (at, n) = self.down.fell;
            let fell = if n > 0 && at.distance(self.pos) < 3.0 { (at, n + 1) } else { (self.pos, 1) };
            self.down = Down { on: true, lock: true, all: self.down.all, fell, ..Down::default() };
        }
    }

    /// The time of the crash view is over. True: it was put somewhere else.
    pub fn crash_over(&mut self, dt: f32, gates: &[Gate], terr: &Terrain) -> bool {
        if !self.real {
            self.respawn(gates, terr);
            return true;
        }
        if is_wing(self.class) || self.drowned || self.is_lost(terr) {
            self.back_to_start(gates, terr);
            return true;
        }
        let lies = self.mot.ground.or(self.mot.roof).is_some() && self.vel.length() < 1.5;
        self.down.late += dt;
        if !lies && self.down.late < LONGEST {
            self.crash_t = 1e-3;
            return false;
        }
        self.crash_t = 0.0;
        self.vel = Vec3::ZERO;
        self.tumble = Vec3::ZERO;
        self.spin = Vec3::ZERO;
        (self.down.rest, self.down.try_at) = (self.pos, self.pos);
        eprintln!("down at {:.1},{:.1},{:.1}", self.pos.x, self.pos.y, self.pos.z);
        false
    }

    /// Once a frame, after all the collisions of the one before.
    pub fn look_deep(&mut self, dt: f32, terr: &Terrain) {
        self.told.1 = (self.told.1 - dt).max(0.0);
        self.light.ago += dt;
        if self.real && !self.on_pad {
            let under = self.pos.y < terr.floor(self.pos) - 0.5;
            self.down.deep = if under { self.down.deep + dt } else { (self.down.deep - dt).max(0.0) };
        }
    }

    /// Fallen out of the world.
    fn is_lost(&self, terr: &Terrain) -> bool {
        !self.pos.is_finite() || self.down.deep > BURIED || self.pos.y < terr.floor(self.pos).min(terr.under(self.pos)) - 5.0
    }

    /// To the start pad with the motors off, a plane on its launcher. The
    /// gates passed stay passed, the clock runs on, and it has its price.
    pub fn back_to_start(&mut self, gates: &[Gate], terr: &Terrain) {
        eprintln!("left at {:.1},{:.1},{:.1}", self.pos.x, self.pos.y, self.pos.z);
        let price = self.price(gates, terr);
        let vs = self.wing.vs;
        place_on_pad(self, terr);
        self.air.calm();
        self.crash_t = 0.0;
        self.drowned = false;
        self.on_pad = false;
        self.rpm = 0.0;
        self.fine(price);
        self.told = (price, TOLD);
        self.down = Down::default();
        if is_wing(self.class) {
            // it waits for the throttle to come down first, too
            wing::wait_for_launch(self, vs);
            // one with wheels isn't on a launcher
            self.down.lock = true;
        } else {
            self.down = Down { on: true, lock: true, rest: self.pos, try_at: self.pos, ..Down::default() };
        }
        for (i, g) in gates.iter().enumerate().take(self.prev.len()) {
            self.prev[i] = g.side_of(self.pos);
        }
        self.ev_respawn = true;
        eprintln!("back to the start, next gate {} ({})", self.next, secs(price));
    }

    /// What a new start costs in a race.
    pub fn fine(&mut self, ms: u32) {
        if self.finished {
            return;
        }
        let ms = ms.min(MOST - self.fined.min(MOST));
        if self.racing {
            self.race_t += ms as f32 / 1000.0;
        }
        if self.racing || self.timed {
            self.fined += ms;
        }
    }

    /// Of the way back to the start from here, ms: the 2 s, and the time for
    /// the metres the next gate is nearer from there. 0: no clock runs.
    pub fn price(&self, gates: &[Gate], terr: &Terrain) -> u32 {
        if !(self.racing || self.timed) || self.finished {
            return 0;
        }
        // one that fell out of the world: where that was, not how deep
        let at = if self.pos.is_finite() { self.pos.with_y(self.pos.y.max(terr.floor(self.pos))) } else { self.down.fell.0 };
        let saved = gates.get(self.next).map_or(0.0, |g| at.distance(g.c) - active_pad().0.distance(g.c));
        (CRASH_PENALTY_S * 1000.0) as u32 + (saved.max(0.0) / PACE * 10.0).round() as u32 * 100
    }

    /// Each step of a quad that isn't crashed: does it lie, does it get away?
    /// True: it lies still, nothing else moves it.
    pub fn lie(&mut self, dt: f32, terr: &Terrain, spec: &DroneSpec) -> bool {
        if !self.real {
            // chosen in the middle of it: nothing holds the motors any more
            self.down = Down::default();
            return false;
        }
        if self.on_pad || self.finished {
            return false;
        }
        if self.is_lost(terr) {
            // through the ground, however that happened
            self.crash_t = 1e-3;
            self.drowned = true;
            return false;
        }
        let touches = self.mot.ground.or(self.mot.roof).is_some();
        let (up, flies) = (!self.on_its_back(), !touches && self.up().y > 0.3);
        let d = &mut self.down;
        d.lock &= self.thr_cmd >= 0.08;
        let runs = self.armed && !d.lock && self.soc > 0.0;
        if !d.on && (self.soc <= 0.0 && touches && self.vel.length() < 0.5 || !up && touches && self.thr_cmd < 0.08) {
            (d.on, d.rest, d.tried) = (true, self.pos, 0.0);
        }
        // a wreck may slide on for a while, that is no flight
        if d.on && !runs {
            d.rest = self.pos;
        }
        if d.on && runs && flies && self.pos.distance(d.rest) > AWAY {
            *d = Down { fell: d.fell, ..Down::default() };
        }
        if d.lock {
            // the stick is up, but nothing hears it
            self.thr_cmd = 0.0;
        }
        let push = spec.max_thrust / (spec.mass * G) * (power::rpm_target(self.thr_cmd, 1.0) / RPM_FULL * NOMINAL_V / spec.rated_v).powi(2);
        let tries = runs && (self.mot.turtle || push > 1.4);
        let level = (self.rot * Vec3::Y).y;
        if self.pos.distance(d.try_at) > 0.7 {
            (d.try_at, d.over, d.turned, d.tried) = (self.pos, false, false, 0.0);
        }
        d.over |= level < 0.2;
        if d.over && !d.turned && level > 0.7 {
            // once: one that falls over again and again is stuck, too
            (d.turned, d.tried) = (true, 0.0);
        }
        if tries && self.pos.y < terr.height(self.pos.x, self.pos.z) + 100.0 {
            // (higher up it is the end of the sky that holds it)
            d.tried += dt;
            d.all += dt;
        }
        if self.is_stuck() && !self.down.on {
            (self.down.on, self.down.rest) = (true, self.pos);
        }
        // Uneven ground and edges would make it creep for ever. (Nothing that
        // falls stays within so little for so long.)
        let d = &mut self.down;
        if !d.on || runs || self.pos.distance(d.still.0) > 0.3 {
            d.still = (self.pos, self.rot, 0.0);
            return false;
        }
        d.still.2 += dt;
        if d.still.2 < 1.0 {
            return false;
        }
        if d.still.2 - dt < 1.0 {
            (d.still.0, d.still.1) = (self.pos, self.rot);
        }
        (self.pos, self.rot) = (d.still.0, d.still.1);
        (self.vel, self.spin) = (Vec3::ZERO, Vec3::ZERO);
        true
    }

    /// Has to be turned over first. On uneven ground it doesn't touch in every
    /// frame.
    pub fn lies_over(&self) -> bool {
        self.on_its_back() || self.mot.ground.or(self.mot.roof).is_none() && self.up().y < 0.35
    }

    pub fn is_stuck(&self) -> bool {
        self.down.tried > STUCK || self.down.all > HOPELESS || self.down.on && self.down.fell.1 > 3
    }

    /// The way back to the start is open.
    pub fn may_go_back(&self) -> bool {
        let pad = spawn::home().0;
        self.real && !is_wing(self.class) && self.down.on && self.crash_t <= 0.0 && !self.on_pad && !self.finished
            && (self.pos.x - pad.x).hypot(self.pos.z - pad.z) > AT_PAD
    }
}

/// The button (or stick) for the way back. It has to be let go once while the
/// quad is down: the switches of a radio may be on all the time.
#[derive(Default)]
pub struct Back {
    /// share of the time held
    pub held: f32,
    free: [bool; 2],
}

impl Back {
    /// True once: go. `sticks` is the other way to ask for it.
    pub fn step(&mut self, may: bool, button: bool, sticks: bool, dt: f32) -> bool {
        if !may {
            *self = Back::default();
            return false;
        }
        self.free[0] |= !button;
        self.free[1] |= !sticks;
        let by = if button && self.free[0] { HOLD } else if sticks && self.free[1] { HOLD_STICKS } else {
            self.held = 0.0;
            return false;
        };
        self.held += dt / by;
        let go = self.held >= 1.0;
        if go {
            *self = Back::default();
        }
        go
    }
}

/// Throttle down and yaw to one side, the old way to disarm. Roll and pitch in
/// the middle: those turn it over.
pub fn stick_sign([pit, rol, yw, thr]: [f32; 4]) -> bool {
    thr < 0.05 && yw.abs() > 0.9 && pit.abs().max(rol.abs()) < 0.3
}

/// How the pilot does things now: with keys, a controller or fingers.
#[derive(Clone, Debug)]
pub enum Hands {
    Keys { flip: String, arm: String, back: String, fix: String },
    /// buttons that are set
    Pad { arm: Option<i8>, back: Option<i8>, fix: Option<i8> },
    Touch,
}

/// What to do now, and the way back with its price. Nothing while there is nothing to do.
pub fn help(d: &Drone, by: &Hands, price: u32) -> Option<(String, String)> {
    if !d.real || !d.down.on || is_wing(d.class) || d.crash_t > 0.0 || d.on_pad || d.finished {
        return None;
    }
    let btn = |b: &Option<i8>, other: &str| b.map_or(other.to_string(), |b| format!("BTN {b}"));
    let first = if d.soc <= 0.0 {
        match by {
            Hands::Keys { fix, .. } => format!("BATTERY EMPTY - {fix}: NEW ONE"),
            Hands::Pad { fix, .. } => format!("BATTERY EMPTY - {}: NEW ONE", btn(fix, "KEY F")),
            Hands::Touch => "BATTERY EMPTY - TAP REPAIR".into(),
        }
    } else if d.is_stuck() {
        "STUCK".into()
    } else if d.down.lock || !d.armed && d.thr_cmd >= 0.08 {
        "THROTTLE DOWN".into()
    } else if !d.armed {
        match by {
            Hands::Keys { arm, .. } => format!("{arm}: ARM"),
            Hands::Pad { arm, .. } => format!("{}: ARM", btn(arm, "KEY X")),
            Hands::Touch => "TAP ARM".into(),
        }
    } else if d.lies_over() {
        match by {
            Hands::Keys { flip, .. } => format!("FLIP: HOLD {flip}"),
            _ => "FLIP: PUSH THE ROLL/PITCH STICK".into(),
        }
    } else {
        "TAKE OFF".into()
    };
    let back = if !d.may_go_back() { String::new() } else {
        let how = match by {
            Hands::Keys { back, .. } => format!("HOLD {back}"),
            Hands::Pad { back: Some(b), .. } => format!("HOLD BTN {b}"),
            Hands::Pad { .. } => "HOLD THROTTLE DOWN + FULL YAW".into(),
            Hands::Touch => "HOLD START".into(),
        };
        format!("{how}: BACK TO START{}", if price > 0 { format!("  {}", secs(price)) } else { String::new() })
    };
    Some((first, back))
}

/// The help over the picture. `held`: share of the time the button is held.
pub fn draw(d: &Drone, by: &Hands, held: f32, price: u32) {
    let (sw, sh) = (screen_width(), screen_height());
    let line = |t: &str, y: f32, size: f32, col: Color| {
        let k = (sw * 0.9 / measure_text(t, None, size as u16, 1.0).width.max(1.0)).min(1.0);
        let w = measure_text(t, None, (size * k) as u16, 1.0).width;
        hud_text(t, (sw - w) / 2.0, y, (size * k).floor(), col);
        w
    };
    if d.told.1 > 0.0 && d.told.0 > 0 && d.crash_t <= 0.0 {
        line(&format!("BACK AT THE START  {}", secs(d.told.0)), sh * 0.33, 26.0, Color::new(1.0, 0.4, 0.3, 1.0));
    }
    let Some((first, back)) = help(d, by, price) else { return };
    let (gold, white) = (Color::new(1.0, 0.85, 0.3, 1.0), WHITE);
    let stuck = d.is_stuck();
    line(&first, sh * 0.40, 34.0, if stuck { Color::new(1.0, 0.4, 0.3, 1.0) } else { gold });
    if !back.is_empty() {
        let size = if stuck { 30.0 } else { 20.0 };
        let y = sh * 0.40 + if stuck { 38.0 } else { 30.0 };
        let w = line(&back, y, size, if stuck { gold } else { white });
        if held > 0.0 {
            let x = (sw - w) / 2.0;
            draw_rectangle(x, y + 9.0, w, 6.0, Color::new(0.0, 0.0, 0.0, 0.5));
            draw_rectangle(x, y + 9.0, w * held.min(1.0), 6.0, Color::new(0.45, 1.0, 0.6, 1.0));
        }
    }
}
