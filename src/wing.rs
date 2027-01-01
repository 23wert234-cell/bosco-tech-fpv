//! Fixed-wing aircraft (classes from `FIRST_WING`): flight model, flight
//! controller, launcher, hitboxes, autopilot and records.
//!
//! Body axes are the game's: +x right, +y up, -z nose. Rates are kept as a
//! rotation vector in body axes: x = nose up, y = nose left, z = left roll.
use super::*;

const RHO: f32 = 1.225;
/// longest physics step: 1/480 s keeps the fastest moment (roll damping of
/// the racer in a dive) far from the stability limit
pub const STEP: f32 = 1.0 / 480.0;
/// full-stick rates; what the aircraft really does is up to the surfaces
const RATE_ROLL: f32 = 540f32.to_radians();
const RATE_PITCH: f32 = 300f32.to_radians();
/// angle mode: largest bank and climb angle
const BANK_MAX: f32 = 68f32.to_radians();
const CLIMB_MAX: f32 = 35f32.to_radians();
/// flight cameras look almost straight ahead on an aeroplane; same option
/// steps as `CAM_TILTS`
pub const CAM_TILTS: [f32; 6] = [0.0, 3.0, 6.0, 9.0, 12.0, 18.0];
/// the MOTORS option by effect: the quad figures would be wrong here
pub const KV_NAMES: [&str; 3] = ["CRUISE", "STOCK", "RACE"];
/// no aircraft gets faster than this, whatever happens to it
const V_MAX: f32 = 90.0;
/// throttle that releases the launcher
const LAUNCH_THR: f32 = 0.35;
const LAUNCH_ACC: f32 = 45.0;
/// launch speed in stall speeds
const LAUNCH_K: f32 = 1.7;

/// One aircraft. Lengths in metres, coefficients per radian on `area`.
pub struct WingSpec {
    pub span: f32,
    pub area: f32,
    cl_max: f32,
    /// zero-lift angle, and how abruptly the flow lets go (higher = sharper)
    a0: f32,
    sharp: f32,
    cd0: f32,
    oswald: f32,
    /// pitch: static margin as stiffness, damping, elevator, nose-down break
    cma: f32,
    cmq: f32,
    cmde: f32,
    brk: f32,
    /// roll: steady pb/2V at full aileron, damping, dihedral, wing drop
    helix: f32,
    clp: f32,
    clb: f32,
    drop: f32,
    /// yaw: weathervane, damping, sideslip at full rudder, adverse yaw
    cnb: f32,
    cnr: f32,
    rud_beta: f32,
    adverse: f32,
    cyb: f32,
    /// radii of gyration (roll, pitch)
    kx: f32,
    kp: f32,
    /// airspeed at which the propeller stops pulling, and total disc area
    v_prop: f32,
    disc: f32,
    /// share of the prop wash that blows over the tail
    wash: f32,
    /// hitbox: fuselage radius, wing height, tip height and sweep; the other
    /// sizes are the model's (`Size`)
    pub fus_r: f32,
    pub wing_y: f32,
    pub tip_y: f32,
    pub tip_z: f32,
    /// wheels, hardest survivable touchdown
    pub wheels: bool,
    pub land_v: f32,
    /// stands level on a nose wheel, not on its tail
    nose_wheel: bool,
    /// acro lets go of the surfaces with the sticks: dihedral and tail bring
    /// it back to level flight
    calm: bool,
    /// flight camera (up, forward)
    pub cam: [f32; 2],
    /// propeller rpm shown for the game's RPM_FULL, and its sound pitch
    pub rpm_k: f32,
    pub pitch_k: f32,
}

const WINGS: [WingSpec; 5] = [
    // 900 mm flying wing: elevons, winglets, pusher
    WingSpec {
        span: 0.90, area: 0.20, cl_max: 1.05, a0: -0.026, sharp: 28.0, cd0: 0.030, oswald: 0.75,
        cma: 0.35, cmq: 2.5, cmde: 0.16, brk: 0.10,
        helix: 0.20, clp: 0.45, clb: 0.04, drop: 0.004,
        cnb: 0.08, cnr: 0.20, rud_beta: 0.10, adverse: 0.003, cyb: 0.35,
        kx: 0.12, kp: 0.10, v_prop: 38.0, disc: 0.032, wash: 0.0,
        fus_r: 0.035, wing_y: 0.0, tip_y: 0.0, tip_z: 0.15,
        wheels: false, land_v: 3.4, cam: [0.05, 0.20], rpm_k: 0.75, pitch_k: 0.80,
        nose_wheel: false, calm: false,
    },
    // 700 mm pylon racer: small wing, big motor, tractor
    WingSpec {
        span: 0.70, area: 0.095, cl_max: 1.0, a0: -0.026, sharp: 38.0, cd0: 0.026, oswald: 0.80,
        cma: 0.45, cmq: 7.0, cmde: 0.24, brk: 0.12,
        helix: 0.15, clp: 0.45, clb: 0.03, drop: 0.010,
        cnb: 0.10, cnr: 0.22, rud_beta: 0.28, adverse: 0.006, cyb: 0.6,
        kx: 0.09, kp: 0.13, v_prop: 60.0, disc: 0.024, wash: 0.7,
        fus_r: 0.028, wing_y: 0.0, tip_y: 0.005, tip_z: 0.02,
        wheels: false, land_v: 3.0, cam: [0.05, 0.05], rpm_k: 0.90, pitch_k: 1.05,
        nose_wheel: false, calm: false,
    },
    // 1600 mm explorer glider: pod and boom, high aspect ratio, pusher
    WingSpec {
        span: 1.60, area: 0.34, cl_max: 1.25, a0: -0.052, sharp: 22.0, cd0: 0.024, oswald: 0.85,
        cma: 0.60, cmq: 9.0, cmde: 0.30, brk: 0.14,
        helix: 0.17, clp: 0.50, clb: 0.08, drop: 0.004,
        cnb: 0.07, cnr: 0.16, rud_beta: 0.30, adverse: 0.012, cyb: 0.30,
        kx: 0.20, kp: 0.20, v_prop: 27.0, disc: 0.050, wash: 0.0,
        fus_r: 0.055, wing_y: 0.055, tip_y: 0.12, tip_z: 0.05,
        wheels: false, land_v: 3.0, cam: [0.06, 0.36], rpm_k: 0.55, pitch_k: 0.62,
        nose_wheel: false, calm: false,
    },
    // 1200 mm twin bush plane: thick slatted wing, big wheels, two tractors
    WingSpec {
        span: 1.20, area: 0.30, cl_max: 1.65, a0: -0.070, sharp: 18.0, cd0: 0.055, oswald: 0.75,
        cma: 0.55, cmq: 9.0, cmde: 0.34, brk: 0.10,
        helix: 0.17, clp: 0.45, clb: 0.06, drop: 0.003,
        cnb: 0.09, cnr: 0.20, rud_beta: 0.32, adverse: 0.012, cyb: 0.45,
        kx: 0.17, kp: 0.17, v_prop: 30.0, disc: 0.065, wash: 0.35,
        fus_r: 0.05, wing_y: 0.06, tip_y: 0.064, tip_z: 0.045,
        wheels: true, land_v: 4.5, cam: [0.09, 0.28], rpm_k: 0.50, pitch_k: 0.68,
        nose_wheel: false, calm: false,
    },
    // 1400 mm trainer: flat-bottomed high wing with dihedral, tractor
    WingSpec {
        span: 1.40, area: 0.33, cl_max: 1.30, a0: -0.060, sharp: 25.0, cd0: 0.038, oswald: 0.80,
        cma: 0.75, cmq: 11.0, cmde: 0.32, brk: 0.16,
        helix: 0.13, clp: 0.50, clb: 0.13, drop: 0.0,
        cnb: 0.08, cnr: 0.20, rud_beta: 0.30, adverse: 0.010, cyb: 0.40,
        kx: 0.18, kp: 0.19, v_prop: 45.0, disc: 0.051, wash: 0.35,
        fus_r: 0.048, wing_y: 0.075, tip_y: 0.133, tip_z: 0.035,
        wheels: true, land_v: 4.2, cam: [0.055, 0.13], rpm_k: 0.42, pitch_k: 0.60,
        nose_wheel: true, calm: true,
    },
];

pub fn wing(class: usize) -> &'static WingSpec {
    &WINGS[class.saturating_sub(FIRST_WING).min(WINGS.len() - 1)]
}

/// Reach of the airframe from the centre of gravity, measured on the model.
#[derive(Clone, Copy)]
pub struct Size {
    pub half: f32,
    pub belly: f32,
    pub nose: f32,
    pub tail: f32,
}

pub fn size(class: usize) -> Size {
    static SIZES: std::sync::OnceLock<[Size; WINGS.len()]> = std::sync::OnceLock::new();
    SIZES.get_or_init(|| std::array::from_fn(|i| measure(FIRST_WING + i)))[class.saturating_sub(FIRST_WING).min(WINGS.len() - 1)]
}

fn measure(class: usize) -> Size {
    let half = wing_model::half_size(class).unwrap_or(Vec3::new(wing(class).span * 0.5, 0.05, 0.3));
    let (lo, hi) = wing_model::bounds(class).unwrap_or((-half, half));
    Size { half: half.x, belly: half.y, nose: -lo.z, tail: hi.z }
}

impl WingSpec {
    pub fn chord(&self) -> f32 {
        self.area / self.span
    }
    fn ar(&self) -> f32 {
        self.span * self.span / self.area
    }
    /// lift slope of a finite wing (Helmbold)
    fn slope(&self) -> f32 {
        let ar = self.ar();
        std::f32::consts::TAU * ar / (2.0 + (4.0 + ar * ar).sqrt())
    }
    fn a_stall(&self) -> f32 {
        self.a0 + self.cl_max / self.slope()
    }
    /// 0 = attached flow, 1 = fully stalled; inverted flight stalls earlier
    fn stalled(&self, a: f32) -> f32 {
        // centred a little past the break, so that lift peaks at cl_max
        let s = self.a_stall() + 1.5 / self.sharp;
        let up = 1.0 / (1.0 + (-self.sharp * 2.0 * (a - s)).clamp(-40.0, 40.0).exp());
        let dn = 1.0 / (1.0 + (self.sharp * 2.0 * (a + s * 0.8)).clamp(-40.0, 40.0).exp());
        (up + dn).min(1.0)
    }
    /// (lift, drag, stalled share): a line with an induced-drag polar that
    /// gives way to a flat plate past the stall, valid for any angle
    fn polar(&self, a: f32) -> (f32, f32, f32) {
        let st = self.stalled(a);
        let line = self.slope() * (a - self.a0);
        let s = a.sin();
        let cl = (1.0 - st) * line + st * 0.95 * (2.0 * a).sin();
        let k = 1.0 / (std::f32::consts::PI * self.oswald * self.ar());
        (cl, self.cd0 + (1.0 - st) * k * line * line + st * 1.9 * s * s, st)
    }
    fn cl_peak(&self) -> f32 {
        (0..120).map(|i| self.polar(i as f32 * 0.25f32.to_radians()).0).fold(0.0, f32::max)
    }
}

/// What the numbers above mean in the air for a loaded aircraft, in m/s.
#[derive(Clone, Copy, Debug)]
pub struct Figures {
    pub stall: f32,
    pub cruise: f32,
    pub top: f32,
    pub glide: f32,
    /// radius of a level turn at cruise and full bank
    pub turn: f32,
}

/// static thrust of an option set relative to stock also moves the speed at
/// which the propeller runs out of pitch
fn v_prop(class: usize, spec: &DroneSpec) -> f32 {
    wing(class).v_prop * (spec.max_thrust / DRONE_SPECS[class].max_thrust).sqrt()
}

fn thrust(class: usize, spec: &DroneSpec, rpm: f32, v: f32) -> f32 {
    let vp = v_prop(class, spec);
    (spec.max_thrust * (rpm * rpm - rpm * v.max(0.0) / vp)).max(-0.03 * spec.max_thrust * (v / vp).powi(2))
}

pub fn figures(class: usize, spec: &DroneSpec) -> Figures {
    let w = wing(class);
    let weight = spec.mass * G;
    let qs = |v: f32| 0.5 * RHO * v * v * w.area;
    let stall = (2.0 * weight / (RHO * w.area * w.cl_peak())).sqrt();
    let k = 1.0 / (std::f32::consts::PI * w.oswald * w.ar());
    let drag = |v: f32| qs(v) * (w.cd0 + k * (weight / qs(v)).powi(2));
    let cl_best = (w.cd0 / k).sqrt().min(w.cl_max * 0.9);
    let mut top = stall;
    while top < 120.0 && thrust(class, spec, 1.0, top) > drag(top) {
        top += 0.1;
    }
    let cruise = (stall * 1.75).min(top * 0.9);
    Figures {
        stall,
        cruise,
        top,
        glide: cl_best / (w.cd0 + k * cl_best * cl_best),
        turn: cruise * cruise / (G * BANK_MAX.tan()),
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Phase {
    /// on the launcher (or in the hand), waiting for throttle
    #[default]
    Held,
    /// the bungee pulls it along its nose
    Bungee,
    Air,
}

/// The part of the flight state only an aeroplane has.
#[derive(Clone, Debug, Default)]
pub struct State {
    pub phase: Phase,
    /// body rates (rad/s)
    pub w: Vec3,
    /// airspeed, angle of attack, stalled share of the wing
    pub air: f32,
    pub alpha: f32,
    pub stall: f32,
    /// stall speed at the present weight (1 g)
    pub vs: f32,
    /// smoothed climb rate for the vario
    pub vario: f32,
    /// touching the ground, and how long it has sat still there
    pub ground: bool,
    still: f32,
    /// must see a closed throttle before the next launch
    wait: bool,
    /// slope of the launch; 0 = not set up yet
    ramp: f32,
    /// the pilot has chosen the direction
    turned: bool,
    /// resting on a building
    roof: bool,
    /// just respawned in the air
    fresh: bool,
    /// where the last frame's sweep of the hitbox started
    pub prev: Vec3,
    /// demo pilot: flying round for another approach
    around: bool,
}

/// Air movement at the aircraft. The strong preset would outrun a small
/// aeroplane, so the total flattens off below 10 m/s; wind blowing up a
/// slope lifts (ridge soaring).
pub fn wind_at(pos: Vec3, gust: Vec3, wind_mult: f32, terr: &Terrain) -> Vec3 {
    let (wr, wc) = WIND_DIR_DEG.to_radians().sin_cos();
    let v = Vec3::new(wr, 0.0, -wc) * (WIND_MS * wind_mult) + gust * 0.6;
    let s = v.length();
    if s < 1e-3 {
        return Vec3::ZERO;
    }
    let v = v * (10.0 * (1.0 - (-s / 10.0).exp()) / s);
    let e = 8.0;
    let gx = (terr.height(pos.x + e, pos.z) - terr.height(pos.x - e, pos.z)) / (2.0 * e);
    let gz = (terr.height(pos.x, pos.z + e) - terr.height(pos.x, pos.z - e)) / (2.0 * e);
    let agl = (pos.y - terr.height(pos.x, pos.z)).max(0.0);
    v + Vec3::Y * ((v.x * gx + v.z * gz) * (-agl / 30.0).exp()).clamp(-1.5, 4.0)
}

/// The air at the aircraft in body axes, with everything about it that takes
/// trigonometry: a step needs it for the rates, the surfaces and the forces.
struct Flow {
    v: Vec3,
    sp: f32,
    q: f32,
    /// sine of the sideslip angle, cosine squared
    sb: f32,
    cb2: f32,
    alpha: f32,
    cl: f32,
    cd: f32,
    stall: f32,
    /// which wing drops in a stall
    side: f32,
}

impl Flow {
    fn new(s: &WingSpec, v: Vec3, w: Vec3) -> Flow {
        let sp = v.length().max(0.01);
        let sb = v.x / sp;
        let alpha = (-v.y).atan2(-v.z);
        let (cl, cd, stall) = s.polar(alpha);
        Flow { v, sp, q: 0.5 * RHO * sp * sp, sb, cb2: 1.0 - sb * sb, alpha, cl, cd, stall, side: (sb * 8.0 + -w.z * 0.5).tanh() }
    }
    /// Less than a span above the ground a wing drags less behind it and
    /// carries a little more: `left` is what is left of the induced drag.
    fn near_ground(&mut self, s: &WingSpec, left: f32) {
        let slope = |ar: f32| ar / (2.0 + (4.0 + ar * ar).sqrt());
        let more = (slope(s.ar() / left) / slope(s.ar())).min(1.15);
        let (was, k) = (self.cl, 1.0 / (std::f32::consts::PI * s.oswald * s.ar()));
        self.cl *= 1.0 + (1.0 - self.stall) * (more - 1.0);
        self.cd += (1.0 - self.stall) * k * (left * self.cl * self.cl - was * was);
    }
    /// Force (N) in body axes.
    fn force(&self, s: &WingSpec, cd_k: f32) -> Vec3 {
        let dir = self.v / self.sp;
        let lift = Vec3::X.cross(dir).normalize_or(Vec3::Y);
        lift * (self.q * s.area * self.cl * self.cb2)
            - dir * (self.q * s.area * (self.cd + s.cd0 * (cd_k - 1.0)))
            - Vec3::X * (self.q * s.area * s.cyb * self.sb)
    }
    /// Moments (Nm, as a rotation vector) in body axes. `jet`: extra dynamic
    /// pressure at the tail.
    fn moment(&self, s: &WingSpec, w: Vec3, [ail, elev, rud]: [f32; 3], jet: f32) -> Vec3 {
        let Flow { sp, q, sb, cb2, alpha: a, cl, stall: st, side, .. } = *self;
        // damping terms: q * rate * length / 2V without the division
        let qd = 0.25 * RHO * sp;
        let (b, c) = (s.span, s.chord());
        let qt = q * cb2 + jet;
        let (p, r) = (-w.z, -w.y);
        let pitch = q * s.area * c * (-s.cma * (a - 0.05).sin() - s.brk * st * a.signum())
            + qt * s.area * c * s.cmde * elev
            - (qd + 0.5 * jet / sp.max(8.0)) * s.area * c * c * s.cmq * w.x;
        let roll = s.area * b * (q * s.helix * s.clp * (1.0 - 0.55 * st) * ail - q * s.clb * sb + q * s.drop * st * side)
            + qd * s.area * b * b * (-s.clp * (1.0 - 1.05 * st) * p + 0.25 * cl * r);
        let yaw = s.area * b * (q * s.cnb * sb + qt * s.cnb * s.rud_beta * rud - q * s.adverse * cl * ail)
            - (qd + 0.5 * jet / sp.max(8.0)) * s.area * b * b * s.cnr * r;
        Vec3::new(pitch, -yaw, -roll)
    }
}

fn inertia(s: &WingSpec, mass: f32) -> Vec3 {
    let (x, y) = (mass * s.kx * s.kx, mass * s.kp * s.kp);
    Vec3::new(y, x + y, x)
}

/// Angle of attack that carries `n` g at airspeed `v`.
fn alpha_for(s: &WingSpec, mass: f32, n: f32, v: f32) -> f32 {
    let cl = n * mass * G / (0.5 * RHO * v * v * s.area).max(0.1);
    s.a0 + cl.clamp(-0.6, s.cl_max * 0.92) / s.slope()
}

/// Stick commands to body rates (nose up, nose right, roll right).
/// Acro: the sticks are rates. Angle: roll (and yaw) command a bank, pitch a
/// climb angle, turns are coordinated and slow flight is protected.
fn want_rates(d: &Drone, s: &WingSpec, mass: f32, air: &Flow, [pitch, roll, yaw]: [f32; 3], rate: [f32; 3]) -> [f32; 3] {
    let vb = air.v;
    let v = vb.length().max(3.0);
    let inv = d.rot.conjugate();
    let down = inv * Vec3::NEG_Y;
    // yaw rate that keeps the ball centred
    let ball = (G * down.x - d.wing.w.z * -vb.y) / v;
    // past the stall more elevator only digs the hole deeper: acro stops in
    // the mush, where letting go is enough to recover, angle short of it
    let (a, lim) = (air.alpha, s.a_stall() * if d.acro { 1.25 } else { 0.95 });
    // the angle of attack grows with what the nose turns faster than the path
    let path = (0.5 * RHO * v * v * s.area * air.cl / mass + G * down.y) / v;
    let safe = |q: f32| if vb.length() > 5.0 { q.min(path + (lim - a) * 9.0).max(path - (lim + a) * 9.0) } else { q };
    if d.acro {
        return [safe(pitch * RATE_PITCH * rate[1]), ball.clamp(-3.0, 3.0), roll * RATE_ROLL * rate[0]];
    }
    let (th, ph, _) = d.euler();
    let slow = v / d.wing.vs.max(1.0);
    let n_max = (0.8 * slow * slow).max(1.06);
    let bank_max = (1.0 / n_max).acos().min(BANK_MAX);
    let bank = ((roll - yaw * 0.6).clamp(-1.0, 1.0) * BANK_MAX).clamp(-bank_max, bank_max);
    // slow in the air the nose has to go down; on wheels it may come up
    let floor = if s.wheels && d.wing.ground { 0.2 } else { -0.35 + (slow - 1.15).max(0.0) * 3.0 };
    let climb = (pitch * CLIMB_MAX).min(floor);
    let ph_t = ph.clamp(-1.3, 1.3);
    let want = climb + alpha_for(s, mass, climb.cos() / ph_t.cos(), v) * ph_t.cos();
    let th_dot = ((want - th) * 4.0).clamp(-1.6, 1.6);
    // turning flight pitches and yaws the body even at constant attitude
    let turn = (G * ph_t.tan() / v).clamp(-3.0, 3.0);
    let (sp, cp) = ph.sin_cos();
    [
        safe(th_dot * cp + turn * th.cos() * sp),
        ball.clamp(-3.0, 3.0),
        ((bank - ph) * 5.0).clamp(-4.5, 4.5) - turn * th.sin(),
    ]
}

/// Deflections that would give the wanted rates, as far as the surfaces go:
/// the model is inverted for a first-order response, so the aircraft holds
/// its attitude at any speed and simply runs out of authority when slow.
fn surfaces(s: &WingSpec, mass: f32, air: &Flow, w: Vec3, jet: f32, want: [f32; 3], rud_stick: f32) -> [f32; 3] {
    let i = inertia(s, mass);
    let Flow { q, sb, stall: st, .. } = *air;
    let m0 = air.moment(s, w, [0.0; 3], jet);
    let ap = (want[0] - w.x) * 14.0;
    let ay = (want[1] + w.y) * 6.0 + sb * 20.0;
    let ar = (want[2] + w.z) * 16.0;
    let qt = (q * (1.0 - sb * sb) + jet).max(1.0) * s.area;
    let ail = (ar * i.z + m0.z) / (q.max(1.0) * s.area * s.span * s.helix * s.clp * (1.0 - 0.55 * st));
    let elev = (ap * i.x - m0.x) / (qt * s.chord() * s.cmde);
    let rud = (ay * i.y + m0.y) / (qt * s.span * s.cnb * s.rud_beta);
    [ail, elev, rud * (1.0 - rud_stick.abs()) + rud_stick].map(|v| v.clamp(-1.0, 1.0))
}

/// The wing's share of `Drone::update`: motor speed, battery, clocks and
/// gates are the same for every aircraft.
pub fn fly(d: &mut Drone, dt: f32, sticks: [f32; 3], wind_mult: f32, rate: [f32; 3], gates: &[Gate], terr: &Terrain, spec: &DroneSpec) {
    d.wing.prev = d.pos;
    if d.crash_t > 0.0 {
        return wreck(d, dt, terr);
    }
    let s = wing(d.class);
    d.wing.vs = (2.0 * spec.mass * G / (RHO * s.area * s.cl_max)).sqrt();
    if d.wing.phase == Phase::Held {
        // something else threw it into the air (dev hooks)
        if d.vel.length() > 3.0 {
            d.wing.phase = Phase::Air;
        } else {
            // away from the pad the pilot turns to where the way is free
            if sticks[2].abs() > 0.1 && (d.pos - active_pad().0).length() > 4.0 {
                d.rot = orient(d.yaw() + sticks[2] * 1.5 * dt, 0.0, 0.0);
                d.wing.ramp = 0.0;
                d.wing.turned = true;
            }
            hold(d, gates, terr);
            d.wing.wait &= d.thr_cmd > 0.15;
            if !d.armed || d.soc <= 0.0 || d.wing.wait || d.thr_cmd < LAUNCH_THR {
                return;
            }
            d.wing.phase = Phase::Bungee;
            eprintln!("wing: launch");
        }
    }
    let mut sticks = sticks;
    let volts = d.pack_v / 22.2;
    let dmg = if d.damaged { DAMAGED_THRUST } else { 1.0 };
    let rpm = d.rpm / RPM_FULL;
    let air = wind_at(d.pos, d.gust, wind_mult, terr);
    let cd_k = 0.7 + 0.3 * spec.drag / DRONE_SPECS[d.class].drag;
    let i = inertia(s, spec.mass);
    let n = (dt / STEP).ceil().max(1.0);
    let h = dt / n;
    // no ground anywhere the airframe can get to in this frame
    let size = size(d.class);
    let reach = 2.0 * size.half.max(size.nose) + 0.4 + V_MAX * dt;
    let high = d.wing.phase != Phase::Bungee && d.pos.y - terr.peak(d.pos.x, d.pos.z, reach) > reach;
    for _ in 0..n as usize {
        if d.wing.phase == Phase::Bungee {
            let dir = Quat::from_axis_angle(d.rot * Vec3::X, -alpha_for(s, spec.mass, 1.0, LAUNCH_K * d.wing.vs)) * d.fwd();
            let v = d.vel.length() + LAUNCH_ACC * h;
            d.vel = dir * v;
            d.pos += d.vel * h;
            if v >= LAUNCH_K * d.wing.vs {
                d.wing.phase = Phase::Air;
                d.wing.w = Vec3::ZERO;
            }
            continue;
        }
        let vb = d.rot.conjugate() * (d.vel - air);
        let t = thrust(d.class, spec, rpm, -vb.z) * volts * volts * dmg;
        let jet = s.wash * t.max(0.0) / s.disc;
        if s.wheels && d.wing.ground && !d.acro {
            // both sideways sticks steer, the wings stay level
            sticks = [sticks[0], 0.0, (sticks[2] - sticks[1]).clamp(-1.0, 1.0)];
        }
        let mut flow = Flow::new(s, vb, d.wing.w);
        if !high {
            let left = aero::wing_near_ground((d.wing_height(terr) + s.wing_y) / s.span);
            if left < 1.0 {
                flow.near_ground(s, left);
            }
        }
        let want = want_rates(d, s, spec.mass, &flow, sticks, rate);
        let rud_stick = if d.acro { (-sticks[2]).clamp(-1.0, 1.0) } else { 0.0 };
        let mut cmd = surfaces(s, spec.mass, &flow, d.wing.w, jet, want, rud_stick);
        if s.calm && d.acro {
            let held = |v: f32| (v.abs() * 12.0).min(1.0);
            let k = [held(sticks[1]), held(sticks[0]), held(sticks[1]).max(held(sticks[2]))];
            cmd = std::array::from_fn(|i| cmd[i] * k[i]);
        }
        if s.wheels && d.wing.ground {
            // rolling, the pedals steer; no turning into the wind
            cmd[2] = (-sticks[2]).clamp(-1.0, 1.0);
        }
        let k = (h / 0.025).min(1.0);
        d.ail += (cmd[0] - d.ail) * k;
        d.elev += (cmd[1] - d.elev) * k;
        d.rud += (cmd[2] - d.rud) * k;
        let m = flow.moment(s, d.wing.w, [d.ail, d.elev, d.rud], jet);
        let mut f = flow.force(s, cd_k);
        f.z -= t;
        d.wing.w += m / i * h;
        if d.damaged {
            // a chipped propeller shakes the airframe
            d.wobble_t += h;
            let (wp, wr) = prop_wobble(d.wobble_t, rpm);
            d.wing.w += Vec3::new(wp, 0.0, wr) * (2.0 * h);
        }
        d.wing.w = d.wing.w.clamp_length_max(25.0);
        d.rot = (d.rot * Quat::from_scaled_axis(d.wing.w * h)).normalize();
        d.vel += (d.rot * (f / spec.mass) - Vec3::Y * G) * h;
        d.vel = d.vel.clamp_length_max(V_MAX);
        d.pos += d.vel * h;
        d.wing.alpha = flow.alpha;
        d.wing.stall = flow.stall;
        d.wing.air = vb.length();
        if high {
            d.wing.ground = false;
        } else {
            touch_ground(d, s, terr, h);
        }
        if d.crash_t > 0.0 {
            break;
        }
    }
    if d.wing.phase == Phase::Bungee {
        d.wing.air = d.vel.length();
    }
    d.wing.vario += (d.vel.y - d.wing.vario) * (dt / 0.4).min(1.0);
    let ceil = (terr.height(d.pos.x, d.pos.z) + 220.0).max(150.0);
    if d.pos.y > ceil {
        d.pos.y = ceil;
        d.vel.y = d.vel.y.min(0.0);
    }
    // sitting still: back into the hand, ready for the next throw
    let slow = (d.wing.ground | std::mem::take(&mut d.wing.roof)) && d.wing.phase == Phase::Air && d.vel.length() < 0.7
        // wheels roll off again by themselves, unless something is in the way
        && (!s.wheels || d.thr_cmd > 0.5);
    d.wing.still = if slow { d.wing.still + dt } else { 0.0 };
    if d.wing.still > if s.wheels { 1.5 } else { 0.6 } {
        d.wing = State { wait: true, vs: d.wing.vs, prev: d.pos, ..State::default() };
        (d.ail, d.elev, d.rud) = (0.0, 0.0, 0.0);
        eprintln!("wing: landed");
    }
}


/// Everything solid around the aircraft, for finding a way out.
pub struct Scene<'a> {
    pub gates: &'a [Gate],
    pub terr: &'a Terrain,
    pub landmarks: &'a [Landmark],
    pub structs: &'a [Prop],
    pub obstacles: &'a [Obstacle],
}

impl Scene<'_> {
    /// (centre, half size) of buildings and of bodies of water
    fn boxes(&self) -> impl Iterator<Item = (Vec3, Vec3)> {
        let solid = |l: &Landmark| {
            let h = l.1 * 0.5;
            if is_water(l) { (l.0 + Vec3::Y * (h.y - 2.25), Vec3::new(h.x, 2.25, h.z)) } else { (l.0, h) }
        };
        self.landmarks.iter().map(solid).chain(self.structs.iter().map(|s| (s.c, s.h)))
    }

    /// The best of `tries` (start, yaw, climb, cost in metres) by how far a
    /// wing of `span` can fly straight ahead, with that distance less the cost.
    fn clearest(&self, span: f32, tries: impl Iterator<Item = (Vec3, f32, f32, f32)>) -> Option<(f32, Vec3, f32, f32)> {
        const LOOK: f32 = 45.0;
        let mut tries = tries.peekable();
        let at = tries.peek()?.0;
        let near = |c: Vec3, r: f32| (c.x - at.x).hypot(c.z - at.z) < LOOK + r;
        let w = span * 0.5 + 0.25;
        let boxes: Vec<(Vec3, Vec3)> = self.boxes()
            .filter(|b| near(b.0, b.1.x.hypot(b.1.z)))
            .map(|(c, h)| (c, h + Vec3::new(w, 0.4, w)))
            .collect();
        let round: Vec<&Obstacle> = self.obstacles.iter().filter(|o| !o.broken() && near(o.p, o.r)).collect();
        let bars: Vec<(Vec3, Vec3)> = self.gates.iter().filter(|g| near(g.c, 4.0)).flat_map(|g| g.bars(self.terr)).collect();
        let steps: Vec<f32> = std::iter::successors(Some(0.3f32), |s| Some(s + 0.4)).take_while(|s| *s < LOOK).collect();
        // `middle`: only the point in the middle, which is quickly known
        let blocked = |from: Vec3, dir: Vec3, s: f32, middle: bool| {
            let tip = Vec3::new(-dir.z, 0.0, dir.x).normalize_or_zero() * w;
            let p = from + dir * s;
            let gap = Vec3::Y * (s * 0.05).clamp(0.1, 1.0);
            let under = |q: Vec3| if solid::active() { solid::is_solid(q) || !middle && solid::is_solid(q - gap) } else { q.y < self.terr.height(q.x, q.z) + gap.y };
            boxes.iter().any(|b| (p - b.0).abs().cmple(b.1).all())
                || round.iter().any(|o| p.y < o.top() + 0.4 && (p.x - o.p.x).hypot(p.z - o.p.z) < o.r * 1.1 + w)
                || bars.iter().any(|b| closest_on_segment(p, b.0, b.1).distance_squared(p) < w * w)
                || [p, p + tip, p - tip].into_iter().take(if middle { 1 } else { 3 }).any(under)
        };
        let mut best: Option<(f32, Vec3, f32, f32)> = None;
        let mut wall = 0usize;
        for (from, yaw, climb, cost) in tries {
            if best.is_some_and(|b| b.0 >= LOOK - cost) {
                continue;
            }
            let dir = heading(yaw, climb);
            // blocked anywhere in here it isn't better than the best so far.
            // Mostly it is the wall that stopped the one before, or one that is
            // found sooner in long strides
            let must = best.map_or(0, |b| steps.partition_point(|s| s - cost <= b.0));
            let here = |i: &usize| blocked(from, dir, steps[*i], false);
            let mid = |i: &usize| blocked(from, dir, steps[*i], true);
            let strides = || (0..8).flat_map(|k| (7 - k..must).step_by(8));
            let mut around = [0, 1, -1, 2, -2].into_iter().filter_map(|k| wall.checked_add_signed(k)).filter(|i| *i < must);
            if let Some(i) = around.find(here).or_else(|| strides().find(mid)).or_else(|| strides().find(here)) {
                wall = i;
                continue;
            }
            let first = (must..steps.len()).find(here);
            wall = first.unwrap_or(wall);
            let score = first.map_or(LOOK, |i| steps[i]) - cost;
            if best.is_none_or(|b| score > b.0) {
                best = Some((score, from, yaw, climb));
            }
        }
        best
    }
}

fn heading(yaw: f32, climb: f32) -> Vec3 {
    Vec3::new(-yaw.sin() * climb.cos(), climb.sin(), -yaw.cos() * climb.cos())
}

/// 0, then ever further to both sides
fn fan(step: f32, n: i32) -> impl Iterator<Item = f32> + Clone {
    (0..=n).flat_map(move |k| [k as f32 * step, -(k as f32) * step]).skip(1)
}

/// Before each frame: find a free way for a launch or a fresh respawn.
pub fn prepare(d: &mut Drone, sc: &Scene) {
    let s = wing(d.class);
    if std::mem::take(&mut d.wing.fresh) && d.crash_t <= 0.0 {
        let v = d.vel.length();
        let (yaw, climb) = (d.yaw(), (d.vel.y / v.max(1.0)).asin());
        let tries = fan(0.2, 15).flat_map(|t| [0.0, 0.15, 0.3, 0.45, 0.65, -0.2].map(|c| (d.pos, yaw + t, climb + c, t.abs() * 8.0 + f32::abs(c) * 10.0)));
        if let Some((_, _, yaw, climb)) = sc.clearest(s.span, tries) {
            d.vel = heading(yaw, climb) * v;
            d.rot = orient(yaw, climb + 0.05, 0.0);
        }
    }
    if d.wing.phase == Phase::Held && d.wing.ramp == 0.0 {
        ready(d, sc);
    }
}

/// Set the aircraft up for a launch: on its ramp, pointing where it can fly.
/// Off the pad that is through the first gate if the way there is free; a
/// boxed-in pad gets a taller ramp or another direction.
fn ready(d: &mut Drone, sc: &Scene) {
    let s = wing(d.class);
    let yaw = d.yaw();
    let gy = sc.terr.floor(d.pos);
    let belly = size(d.class).belly;
    let f = heading(yaw, 0.0);
    let base = Vec3::new(d.pos.x, d.pos.y.max(gy + belly + 0.35), d.pos.z);
    let first = sc.gates.get(d.next).filter(|g| (g.c - base).length() < 40.0 && (g.c - base).normalize_or_zero().dot(f) > 0.8);
    // a level strip in front of a plane with wheels is a runway
    let rough = (1..=9).map(|k| {
        let p = base + f * (k as f32 * 2.0);
        (sc.terr.floor(p) - gy).abs()
    });
    if s.wheels && first.is_none() && rough.fold(0.0, f32::max) < 0.5 {
        let strip = [(base, yaw, 0.055, 0.0), (base + f * 10.0 + Vec3::Y * 0.6, yaw, 0.25, 0.0)];
        if strip.into_iter().all(|t| sc.clearest(s.span, [t].into_iter()).is_some_and(|b| b.0 > 35.0)) {
            d.pos.y = gy + belly;
            d.wing.phase = Phase::Air;
            d.wing.ground = true;
            return;
        }
    }
    let aim = first.map(|g| {
        let to = g.c + Vec3::Y * (g.height() * 0.5) - base;
        to.y.atan2(to.x.hypot(to.z)).clamp(0.05, 0.8)
    });
    let want = aim.unwrap_or(0.21);
    let turns = fan(0.2, if d.wing.turned { 0 } else { 15 });
    let under = sc.boxes().filter(|b| (base.x - b.0.x).abs() < b.1.x && (base.z - b.0.z).abs() < b.1.z);
    let roof = under.map(|b| b.0.y + b.1.y).fold(base.y, f32::max) - base.y;
    let tries = [0.0f32, 1.5, 4.0, 8.0, roof + 0.9].into_iter().flat_map(|up| {
        turns.clone().flat_map(move |t| {
            [want, 0.12, 0.21, 0.32, 0.45, 0.6, 0.8].map(move |r| (base + Vec3::Y * up, yaw + t, r, t.abs() * 8.0 + (r - want).abs() * 10.0 + up.min(8.0) * 2.0))
        })
    });
    let (_, at, yaw, ramp) = sc.clearest(s.span, tries).unwrap_or((0.0, base, yaw, want));
    d.pos = at;
    d.wing.prev = at;
    d.wing.ramp = ramp;
    // the wing carries 1 g at launch speed at this angle
    d.rot = orient(yaw, ramp + s.a0 + s.cl_max / (LAUNCH_K * LAUNCH_K) / s.slope(), 0.0);
}

/// Is there a way into the air for this aircraft from a place on the ground or
/// a roof? It may lead another way than `yaw`, or need a taller ramp.
pub fn can_launch(class: usize, at: Vec3, yaw: f32, sc: &Scene) -> bool {
    let mut d = Drone::new();
    d.class = class;
    (d.pos, d.rot) = (at + Vec3::Y * 0.06, orient(yaw, 0.0, 0.0));
    ready(&mut d, sc);
    let s = wing(class);
    let (rolls, yaw) = (d.wing.phase == Phase::Air, d.yaw());
    let climb = if rolls { 0.055 } else { d.wing.ramp };
    let to = |far: f32| d.pos + heading(yaw, climb) * far;
    // thin walls and branches too, which have no inside
    let hits = places::blocks(to(0.5), to(35.0), s.span * 0.5 + 0.3, 0.1) == Some(true);
    !hits && (rolls || sc.clearest(s.span, [(d.pos, yaw, climb, 0.0)].into_iter()).is_some_and(|b| b.0 > 40.0))
}

/// Waiting for the throttle.
pub fn hold(d: &mut Drone, gates: &[Gate], terr: &Terrain) {
    if d.wing.ramp == 0.0 {
        ready(d, &Scene { gates, terr, landmarks: &[], structs: &[], obstacles: &[] });
    }
    d.vel = Vec3::ZERO;
    d.wing.w = Vec3::ZERO;
    d.wing.prev = d.pos;
}

/// Belly, nose, tail and wing tips against the terrain. Slow and level it
/// slides (or rolls) to a stop; nose first or a wing tip at speed is a crash.
fn touch_ground(d: &mut Drone, s: &WingSpec, terr: &Terrain, h: f32) {
    d.wing.ground = false;
    let size = size(d.class);
    let nose = d.pos + d.fwd() * size.nose;
    let reach = size.half + 0.3;
    let far = |p: Vec3| p.y - terr.height(p.x, p.z) > reach;
    if far(d.pos) && far(nose) {
        return;
    }
    let n = terr.normal(d.pos.x, d.pos.z);
    let v = d.vel.length();
    let into = -d.vel.dot(n);
    let bank = (d.rot * Vec3::X).dot(n).abs();
    let tail_y = -size.belly * 0.4;
    // a block's side is a wall, not ground to be lifted onto
    let step = if solid::active() { 0.05 + d.vel.y.abs() * h } else { f32::MAX };
    let mut up = 0.0f32;
    let mut hit = [false; 5];
    for (k, p) in [
        Vec3::new(0.0, -s.fus_r * 0.6, -size.nose),
        Vec3::new(0.0, -size.belly, 0.0),
        Vec3::new(0.0, tail_y, size.tail),
        Vec3::new(-size.half, s.tip_y, s.tip_z),
        Vec3::new(size.half, s.tip_y, s.tip_z),
    ]
    .into_iter()
    .enumerate()
    {
        let q = d.pos + d.rot * p;
        let pen = terr.floor(q) - q.y;
        // open ground rises towards the aircraft as steeply as it lies
        let step = if pen >= step { step + (v * h + 0.05) * places::grade(q.x, q.z) } else { step };
        if pen > 0.0 && pen < step {
            hit[k] = true;
            up = up.max(pen);
        }
    }
    if up == 0.0 {
        return;
    }
    let tip = (hit[3] || hit[4]) && bank > 0.3 && (v > d.wing.vs || into > 2.0);
    if tip || into > if hit[0] { s.land_v * 0.75 } else { s.land_v } {
        d.pos.y += up;
        d.crash(v.max(into), n);
        return;
    }
    d.wing.ground = true;
    d.pos.y += up;
    if into > 0.0 {
        if into > 1.0 {
            d.ev_bump = true;
            d.ev_pan = 0.0;
        }
        d.vel += n * (into * if s.wheels { 1.12 } else { 1.0 });
    }
    // the ground levels the wings, and lowers the nose as the lift fades
    let nb = d.rot.conjugate() * n;
    let heavy = (1.0 - (v / (d.wing.vs * 1.05).max(1.0)).powi(2)).clamp(0.0, 1.0);
    // a tail dragger sits on its tail wheel
    let rest = if s.nose_wheel { 0.0 } else if s.wheels { (size.belly + tail_y).atan2(size.tail) } else { 0.03 };
    let k = 14.0 * h;
    d.wing.w.z += (-6.0 * nb.x.atan2(nb.y) - d.wing.w.z) * k * heavy.max(0.4);
    d.wing.w.x += (6.0 * (rest - (-nb.z).clamp(-1.0, 1.0).asin()) - d.wing.w.x) * k * heavy;
    if hit[0] {
        d.wing.w.x = d.wing.w.x.max(0.6);
    }
    if s.nose_wheel {
        // no lower than the wheel lets it
        d.wing.w.x = d.wing.w.x.max(6.0 * nb.z.clamp(0.0, 1.0));
    }
    if hit[2] && !hit[1] {
        d.wing.w.x = d.wing.w.x.min(0.0);
    }
    let steer = if s.wheels { -d.rud * v.min(4.0) * 0.4 } else { 0.0 };
    d.wing.w.y += (steer - d.wing.w.y) * k * if s.wheels { heavy.max(0.7) } else { heavy };
    let mut mu = 0.4;
    if s.wheels {
        let side = d.rot * Vec3::X;
        let slip = d.vel.dot(side);
        d.vel -= side * slip * (1.0 - (-10.0 * h).exp());
        mu = if d.thr_cmd < 0.05 { 0.3 } else { 0.04 };
    }
    let vt = d.vel - n * d.vel.dot(n);
    let sp = vt.length();
    let brake = mu * G * h * heavy.max(0.15);
    d.vel -= vt * (brake / sp.max(1e-3)).min(1.0);
    if sp < 0.3 && d.thr_cmd < 0.15 {
        d.vel = Vec3::ZERO;
    }
}

/// Crashed: a tumbling airframe without lift until the respawn.
fn wreck(d: &mut Drone, dt: f32, terr: &Terrain) {
    d.rot = (d.rot * Quat::from_scaled_axis(d.tumble * dt)).normalize();
    d.tumble *= (-1.2 * dt).exp();
    d.vel.y -= G * dt;
    d.vel /= 1.0 + 0.04 * d.vel.length() * dt;
    d.pos += d.vel * dt;
    let gy = terr.floor(d.pos) + 0.08;
    if d.pos.y < gy {
        d.pos.y = gy;
        let n = terr.normal(d.pos.x, d.pos.z);
        let vn = d.vel.dot(n);
        if vn < 0.0 {
            d.vel -= n * vn * 1.25;
        }
        d.vel *= (-5.0 * dt).exp();
        d.tumble *= (-12.0 * dt).exp();
    }
    d.wing.air = d.vel.length();
    d.wing.stall = 0.0;
}

/// Back on the launcher after a crash, until the throttle has been down.
pub fn wait_for_launch(d: &mut Drone, vs: f32) {
    d.wing = State { vs, wait: true, prev: d.pos, ..State::default() };
    (d.ail, d.elev, d.rud) = (0.0, 0.0, 0.0);
}

/// After a crash: back in the air in the last gate at flying speed, turned
/// towards the next one. Before the first gate it starts from the launcher.
pub fn respawn(d: &mut Drone, gates: &[Gate], terr: &Terrain) {
    let vs = d.wing.vs.max(6.0);
    d.wing = State { vs, prev: d.pos, ..State::default() };
    (d.ail, d.elev, d.rud) = (0.0, 0.0, 0.0);
    let Some(g) = d.next.checked_sub(1).and_then(|i| gates.get(i)) else { return };
    let n = g.normal();
    d.pos = g.c + n * 3.0 + Vec3::Y * (g.height() * 0.5);
    d.pos.y = d.pos.y.max(terr.under(d.pos) + 2.5);
    let (mut yaw, mut climb) = (g.yaw + std::f32::consts::PI, 0.0f32);
    if let Some(t) = gates.get(d.next) {
        let to = t.c + Vec3::Y * (t.height() * 0.5) - d.pos;
        yaw += wrap((-to.x).atan2(-to.z) - yaw).clamp(-0.9, 0.9);
        climb = to.y.atan2(to.x.hypot(to.z)).clamp(-0.2, 0.4);
    }
    for k in 1..=8 {
        let p = d.pos + heading(yaw, 0.0) * (k as f32 * 5.0);
        climb = climb.max((terr.under(p) + 2.5 - d.pos.y).atan2(k as f32 * 5.0).min(0.5));
    }
    d.rot = orient(yaw, climb + 0.05, 0.0);
    d.vel = heading(yaw, climb) * (vs * 1.9);
    d.rpm = RPM_FULL * 0.5;
    d.wing.phase = Phase::Air;
    d.wing.prev = d.pos;
    d.wing.fresh = true;
}

fn wrap(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

// ---- hitbox: a fuselage capsule and a line along each wing ----

/// (from, to, radius, is a wing) for an aircraft at `pos`
fn parts(d: &Drone, pos: Vec3) -> [(Vec3, Vec3, f32, bool); 4] {
    let s = wing(d.class);
    let at = |x: f32, y: f32, z: f32| pos + d.rot * Vec3::new(x, y, z);
    let root = at(0.0, s.wing_y, 0.0);
    let size = size(d.class);
    let h = size.half;
    [
        (at(0.0, 0.0, s.fus_r - size.nose), at(0.0, 0.0, size.tail - s.fus_r), s.fus_r, false),
        // down to the belly or the wheels
        (at(0.0, 0.0, 0.0), at(0.0, -size.belly, 0.0), 0.0, false),
        (root, at(-h, s.tip_y, s.tip_z), 0.0, true),
        (root, at(h, s.tip_y, s.tip_z), 0.0, true),
    ]
}

fn reach(class: usize) -> f32 {
    let s = size(class);
    s.half.max(s.tail).max(s.nose) + 0.1
}

/// Try the hitbox along this frame's path, in steps no wall can slip through.
/// `test` gives the push-out normal, the depth and the point of contact.
fn sweep(d: &mut Drone, test: impl Fn(Vec3, Vec3, f32) -> Option<(Vec3, f32, Vec3)>) -> Option<(Vec3, bool, Vec3)> {
    let to = d.pos;
    let len = (to - d.wing.prev).length();
    // a respawn or a restart is not a flight path
    let from = if len < 6.0 { d.wing.prev } else { to };
    let steps = (len.min(6.0) / 0.04).ceil().max(1.0);
    for k in 1..=steps as usize {
        let p = from.lerp(to, k as f32 / steps);
        for (a, b, r, tip) in parts(d, p) {
            if let Some((n, pen, at)) = test(a, b, r) {
                d.pos = p + n * pen;
                if d.vel.dot(n) > -1.0 {
                    // a graze: the rest of the way goes along the surface
                    let rest = to - p;
                    d.pos += rest - n * rest.dot(n).min(0.0);
                }
                return Some((n, tip, at - p));
            }
        }
    }
    None
}

/// Bounce off or break up; returns the speed into the obstacle.
fn strike(d: &mut Drone, n: Vec3, tip: bool, lever: Vec3) -> f32 {
    let impact = -d.vel.dot(n);
    if impact <= 0.0 {
        return 0.0;
    }
    let level = n.y > 0.7;
    d.vel += n * impact * if level { 1.0 } else { 1.2 };
    // a clipped wing swings the nose round
    d.wing.w += (d.rot.conjugate() * lever.cross(n)) * (impact * if tip { 1.5 } else { 0.5 });
    let s = wing(d.class);
    if impact > if level { s.land_v } else if tip { 3.0 } else { 4.0 } {
        d.crash(d.vel.length().max(impact), n);
    } else if impact > 0.5 {
        d.ev_bump = true;
        d.ev_pan = d.pan_from_normal(n);
    }
    if level && impact < s.land_v {
        // down on a roof: it slides or rolls to a stop as on the ground
        let mu = if s.wheels && d.thr_cmd > 0.05 { 0.04 } else { 0.4 };
        Drone::apply_surface_friction(&mut d.vel, n, impact, mu);
        d.wing.roof = true;
    }
    impact
}

fn samples(a: Vec3, b: Vec3) -> impl Iterator<Item = Vec3> {
    let n = ((b - a).length() / 0.1).ceil().max(1.0) as usize;
    (0..=n).map(move |i| a.lerp(b, i as f32 / n as f32))
}

pub fn collide_aabb(d: &mut Drone, c: Vec3, h: Vec3) {
    let m = reach(d.class);
    let (lo, hi) = (d.pos.min(d.wing.prev) - m, d.pos.max(d.wing.prev) + m);
    if lo.cmpgt(c + h).any() || hi.cmplt(c - h).any() {
        return;
    }
    let vel = d.vel;
    let hit = sweep(d, |a, b, r| {
        samples(a, b).find_map(|p| {
            let l = p - c;
            let q = l.clamp(-h, h);
            let out = l - q;
            let dist = out.length();
            if dist > 0.0 && dist >= r {
                return None;
            }
            if dist > 1e-5 {
                return Some((out / dist, r - dist, p));
            }
            // inside: out through the face it came in by, or the nearest
            let f = h - l.abs();
            let out = -vel * l.signum();
            let f = if vel.length() > 2.0 && out.max_element() > 0.0 { f / out.max(Vec3::splat(1e-3)) } else { f };
            let (n, pen) = if f.x <= f.y && f.x <= f.z {
                (Vec3::X * l.x.signum(), h.x - l.x.abs())
            } else if f.y <= f.z {
                (Vec3::Y * l.y.signum(), h.y - l.y.abs())
            } else {
                (Vec3::Z * l.z.signum(), h.z - l.z.abs())
            };
            Some((n, pen + r, p))
        })
    });
    if let Some((n, tip, lever)) = hit {
        strike(d, n, tip, lever);
    }
}

/// The blocks of Block World.
pub fn collide_blocks(d: &mut Drone) {
    let m = Vec3::splat(reach(d.class));
    if solid::is_free(d.pos.min(d.wing.prev) - m, d.pos.max(d.wing.prev) + m) {
        return;
    }
    let was = d.wing.prev;
    let hit = sweep(d, |a, b, r| samples(a, b).find_map(|p| solid::push_out(p, r).map(|(n, pen)| (n, pen, p))));
    if let Some((n, tip, lever)) = hit {
        strike(d, n, tip, lever);
    }
    if d.pos.distance(was) < 6.0 {
        d.pos = places::held(was, d.pos);
        // out of one wall can be into the next, as for the quads: rather back
        // where it was, if that is a free place (a wreck finds its own way out)
        let inside = |p: Vec3| solid::is_solid(p + Vec3::Y * 0.05);
        if d.crash_t <= 0.0 && hit.is_some() && inside(d.pos) && !inside(was) && !solid::is_solid(was) {
            d.pos = was;
        }
    }
}

/// Closest points of two segments.
fn closest(a: Vec3, b: Vec3, c: Vec3, e: Vec3) -> (Vec3, Vec3) {
    let (u, v, w) = (b - a, e - c, a - c);
    let (uu, uv, vv) = (u.length_squared(), u.dot(v), v.length_squared());
    let den = uu * vv - uv * uv;
    let t = if den > 1e-6 { ((uv * v.dot(w) - vv * u.dot(w)) / den).clamp(0.0, 1.0) } else { 0.0 };
    let q = closest_on_segment(a + u * t, c, e);
    (closest_on_segment(q, a, b), q)
}

pub fn collide_gates(d: &mut Drone, gates: &mut [Gate], terr: &Terrain) {
    let reach = reach(d.class) + BAR_R;
    let (next, all) = (d.next, gates.len());
    for (_, g) in gates.iter_mut().enumerate().filter(|(i, _)| crate::custom::is_there(*i, next, all)) {
        // the frame is flat: on this frame's way it has to come within reach
        let (now, was) = (g.side_of(d.pos), g.side_of(d.wing.prev));
        if (g.c - d.pos).length_squared() > 15.0 * 15.0 || now.min(was) > reach || now.max(was) < -reach {
            continue;
        }
        let bars = g.bars(terr);
        let hit = sweep(d, |a, b, r| {
            bars.iter().find_map(|&(p, q)| {
                let (x, y) = closest(a, b, p, q);
                let dist = (x - y).length();
                (dist < r + BAR_R).then(|| ((x - y) / dist.max(1e-4), r + BAR_R - dist, x))
            })
        });
        if let Some((n, tip, lever)) = hit {
            let n = if n.length_squared() < 0.5 { -d.vel.normalize_or(Vec3::Z) } else { n };
            if strike(d, n, tip, lever) > 0.0 {
                g.flash = 1.0;
            }
        }
    }
}

/// Trees, rocks and crates: same breaking rules as for the quads.
pub fn collide_obstacle(o: &mut Obstacle, d: &mut Drone) -> bool {
    let m = reach(d.class);
    let (lo, hi) = (d.pos.min(d.wing.prev) - m, d.pos.max(d.wing.prev) + m);
    let r = o.r * 1.2;
    if lo.y > o.top() || hi.y < o.p.y - 0.2 || lo.x > o.p.x + r || hi.x < o.p.x - r || lo.z > o.p.z + r || hi.z < o.p.z - r {
        return false;
    }
    let (base, top) = (o.p, o.top());
    let ob = &*o;
    let hit = sweep(d, |a, b, r| {
        samples(a, b).find_map(|p| {
            if p.y < base.y - r || p.y > top + r {
                return None;
            }
            let rr = ob.effective_radius(p.y.clamp(base.y, top)) + r;
            let l = Vec3::new(p.x - base.x, 0.0, p.z - base.z);
            let dist = l.length();
            (dist < rr).then(|| (l.normalize_or(Vec3::X), rr - dist, p))
        })
    });
    let Some((n, tip, lever)) = hit else { return false };
    o.flash = 1.0;
    let impact = (-d.vel.dot(n)).max(0.0);
    if impact > OBSTACLE_DMG_MIN_V {
        o.hp -= impact;
    }
    if o.broken() {
        o.fall_dir = -n;
        d.vel *= OBSTACLE_BREAK_KEEP;
        return true;
    }
    strike(d, n, tip, lever);
    true
}

// ---- autopilot: angle-mode sticks (pitch, roll, yaw, throttle) ----

/// Steer the flight path at a point and hold a speed.
fn steer(d: &Drone, aim: Vec3, speed: f32, terr: &Terrain, clear: f32) -> [f32; 4] {
    let s = wing(d.class);
    let spec = &DRONE_SPECS[d.class];
    let to = aim - d.pos;
    let dist = to.x.hypot(to.z).max(4.0);
    let v = d.vel.length().max(4.0);
    let track = if d.vel.x.hypot(d.vel.z) > 2.0 { (-d.vel.x).atan2(-d.vel.z) } else { d.yaw() };
    // positive = the point is to the right; looks ahead by the time it takes
    // to roll out of the present bank
    let turning = G * d.euler().1.clamp(-1.2, 1.2).tan() / v;
    let eta = -wrap((-to.x).atan2(-to.z) - track) - turning * (0.1 + 0.15 * s.span);
    let acc = if eta.abs() > 1.5 { 99.0 * eta.signum() } else { 2.0 * v * v / dist * eta.sin() };
    let bank = (acc / G).atan().clamp(-BANK_MAX, BANK_MAX);
    let mut climb = to.y.atan2(dist);
    if clear > 0.0 {
        let f = Vec3::new(-track.sin(), 0.0, -track.cos());
        for k in [4.0f32, 8.0, 14.0, 22.0, 34.0] {
            if k < dist {
                let p = d.pos + f * k;
                climb = climb.max((terr.under(p) + clear - d.pos.y).atan2(k));
            }
        }
    }
    let climb = climb.clamp(-0.55, 0.55);
    let path = (d.vel.y / v).clamp(-1.0, 1.0).asin();
    let pit = (climb + 0.5 * (climb - path)) / CLIMB_MAX;
    // throttle for drag, climb and speed error, with the turn's extra drag
    let q = 0.5 * RHO * d.wing.air.max(4.0).powi(2) * s.area;
    let k = 1.0 / (std::f32::consts::PI * s.oswald * s.ar());
    let cl = spec.mass * G / (q * bank.cos().max(0.4));
    let need = q * (s.cd0 + k * cl * cl) + spec.mass * (G * climb.sin() + 1.5 * (speed - d.wing.air));
    let adv = d.wing.air / s.v_prop;
    let rpm = 0.5 * (adv + (adv * adv + 4.0 * need.max(0.0) / spec.max_thrust).sqrt());
    let thr = (rpm - RPM_IDLE / RPM_FULL) / (1.0 - RPM_IDLE / RPM_FULL);
    let thr = if d.wing.phase == Phase::Air { thr } else { 0.8 };
    [pit.clamp(-1.0, 1.0), bank / BANK_MAX, 0.0, thr.clamp(0.0, 1.0)]
}

/// Demo pilot: fly the gates in order, joining the line through each opening
/// early, and go round again when the turn doesn't fit.
pub fn demo(d: &mut Drone, gates: &[Gate], terr: &Terrain) -> [f32; 4] {
    let vs = d.wing.vs.max(7.0);
    let Some(g) = gates.get(d.next) else {
        let f = d.fwd();
        return steer(d, d.pos + Vec3::new(f.x, 0.0, f.z) * 30.0, 1.7 * vs, terr, 6.0);
    };
    let c = g.c + Vec3::Y * (g.height() * 0.5);
    let n = g.normal();
    let along = -g.side_of(d.pos);
    let off = (d.pos - c).dot(g.side());
    let v = d.vel.length().max(vs);
    let r = v * v / (G * 1.8);
    let heading = Vec3::new(d.vel.x, 0.0, d.vel.z).normalize_or(n);
    let to = Vec3::new(c.x - d.pos.x, 0.0, c.z - d.pos.z);
    // the circle through the opening tangent to the present course
    let sin = heading.cross(to.normalize_or(n)).y.abs();
    let tight = to.length() < 2.0 * r * if heading.dot(to) < 0.0 { 1.0 } else { sin } * 1.05;
    if d.wing.phase != Phase::Air {
        d.wing.around = false;
    } else if along <= 0.0 || tight && along < 40.0 && off.abs() + 0.5 > g.half_width() {
        d.wing.around = true;
    }
    if d.wing.around {
        // out in front of the gate, on the side we are already on
        let p = c - n * (3.0 * r).clamp(30.0, 60.0) + Vec3::Y * 4.0;
        if along > 1.2 * r && (d.pos - p).length() < 1.6 * r || along > 2.5 * r && heading.dot(n) > 0.5 && off.abs() < along * 0.6 {
            d.wing.around = false;
        }
        return steer(d, p, 1.7 * vs, terr, 5.0);
    }
    // a point on the gate's axis ahead of us, past the plane when close
    let lead = (to.length() * 0.7).clamp(5.0, 30.0);
    let aim = c - n * (along - lead).max(-4.0);
    let mut out = steer(d, aim, 1.75 * vs, terr, if to.length() > 14.0 { 2.0 } else { 0.0 });
    // height is judged at the gate, not at the point on the axis
    let slope = (c.y - d.pos.y).atan2(to.length().max(4.0));
    let path = (d.vel.y / v).clamp(-1.0, 1.0).asin();
    if to.length() <= 14.0 || out[0] * CLIMB_MAX < slope {
        out[0] = ((slope + 0.6 * (slope - path)) / CLIMB_MAX).clamp(-1.0, 1.0);
    }
    out
}

/// Return to home: climb on the way back, then circle over the pad until the
/// pilot takes over.
pub fn rth_step(phase: Rth, d: &Drone, home: Vec3, terr: &Terrain) -> (Rth, [f32; 4]) {
    let vs = d.wing.vs.max(7.0);
    let alt = home.y + RTH_ALT;
    let to = Vec3::new(home.x - d.pos.x, 0.0, home.z - d.pos.z);
    let dist = to.length();
    let ring = 32.0;
    let next = match phase {
        Rth::Off => Rth::Off,
        _ if dist < ring * 1.6 && d.pos.y > alt - 5.0 => Rth::Hold(0.0),
        _ if d.pos.y > alt - 5.0 => Rth::Cruise,
        // the circle is wide enough to drift out of a little
        Rth::Hold(_) if dist < ring * 3.0 => Rth::Hold(0.0),
        _ => Rth::Climb,
    };
    // around the pad: a point a sixth of a turn further along the ring
    let out = -to.normalize_or(Vec3::X);
    let mut aim = if dist < ring * 2.0 {
        let cw = d.vel.cross(out).y > 0.0;
        home + Quat::from_rotation_y(if cw { -1.0 } else { 1.0 }) * out * ring
    } else {
        home
    };
    aim.y = alt.max(terr.height(d.pos.x, d.pos.z) + 15.0);
    let mut cmd = steer(d, aim, 1.7 * vs, terr, 12.0);
    if (d.pos.y - aim.y).abs() < 25.0 {
        // far from home the slope to the pad is too shallow to gain height
        cmd[0] = cmd[0].max(((aim.y - d.pos.y) * 0.08).clamp(-0.5, 0.6));
    } else if d.pos.y < aim.y {
        cmd[0] = cmd[0].max(0.6);
        cmd[3] = cmd[3].max(0.85);
    }
    (next, cmd)
}

// ---- options, records ----

/// Build options as an aeroplane sees them: it has no frame style.
pub fn build_for(class: usize, mut b: DroneBuild) -> DroneBuild {
    if is_wing(class) {
        b.frame_style = 0;
    }
    b
}

const RECORD_TAG: &str = " (WING)";

/// Records and ghosts of aeroplanes live beside the quads' under their own
/// name; the quads' keep the name they always had.
pub fn record_key(course: &str, class: usize) -> String {
    if is_wing(class) { format!("{course}{RECORD_TAG}") } else { course.to_string() }
}

/// (course, set with an aeroplane) of a record key
pub fn record_course(key: &str) -> (&str, bool) {
    key.strip_suffix(RECORD_TAG).map_or((key, false), |c| (c, true))
}

// ---- sound, OSD, drawing ----

/// `prop_rpm_pitch_and_gains` for one slow-turning propeller: lower, no
/// quad whine, and silent when the motor is off in a glide.
pub fn sound(class: usize, rpm: f32, damaged: bool, t: f32) -> (f32, f32, f32, f32) {
    let k = wing(class).pitch_k;
    let (pp, pg, ep, eg) = prop_rpm_pitch_and_gains(rpm, 1.0, damaged, t);
    let on = ((rpm - 0.08) / 0.14).clamp(0.0, 1.0);
    (pp * k, pg * 0.55 * on, ep * k, eg * 1.5 * on)
}

/// Climb rate and glide line under the speed readout.
pub fn vario_text(d: &Drone) -> String {
    let flat = d.vel.x.hypot(d.vel.z);
    if d.thr_cmd < 0.05 && d.wing.vario < -0.2 && d.wing.phase == Phase::Air && !d.wing.ground {
        format!("VS{:+.1}  GLIDE {:.0}:1", d.wing.vario, (flat / -d.wing.vario).min(99.0))
    } else {
        format!("VS{:+.1}M/S", d.wing.vario)
    }
}

/// Is the wing about to let go (or has it)?
pub fn stall_warning(d: &Drone) -> bool {
    d.crash_t <= 0.0
        && !d.on_pad
        && d.wing.phase == Phase::Air
        && !d.wing.ground
        && d.wing.alpha.abs() > wing(d.class).a_stall() * 0.92
}

pub fn draw_ghost(class: usize, pos: Vec3, rot: Quat) {
    let (s, z) = (wing(class), size(class));
    let col = Color::new(0.45, 0.9, 1.0, 0.55);
    let m = Mat4::from_rotation_translation(rot, pos);
    unsafe { get_internal_gl() }.quad_gl.push_model_matrix(m);
    draw_cube(Vec3::new(0.0, 0.0, (z.tail - z.nose) * 0.5), Vec3::new(s.fus_r * 1.6, s.fus_r * 1.6, z.nose + z.tail), None, col);
    draw_cube(Vec3::new(0.0, s.wing_y, 0.0), Vec3::new(s.span, 0.02, s.chord()), None, col);
    unsafe { get_internal_gl() }.quad_gl.pop_model_matrix();
}

/// Navigation lights at night, in metres under the airframe's matrix: red
/// left, green right, white on the tail, and the strip's colour on the belly.
pub fn draw_lights(class: usize, led: [f32; 3]) {
    let (s, z) = (wing(class), size(class));
    let lamp = |p: Vec3, c: [f32; 3]| {
        draw_cube(p, Vec3::splat(0.024), None, Color::new(c[0], c[1], c[2], 1.0));
        for (r, a) in [(0.035, 0.35), (0.07, 0.15)] {
            draw_sphere_ex(p, r, None, Color::new(c[0], c[1], c[2], a), DrawSphereParams { rings: 6, slices: 8, ..Default::default() });
        }
    };
    lamp(Vec3::new(-z.half - 0.008, s.tip_y, s.tip_z), [1.0, 0.12, 0.10]);
    lamp(Vec3::new(z.half + 0.008, s.tip_y, s.tip_z), [0.10, 1.0, 0.25]);
    lamp(Vec3::new(0.0, 0.0, z.tail + 0.01), [1.0, 1.0, 1.0]);
    lamp(Vec3::new(0.0, -s.fus_r - 0.008, 0.0), led);
}

/// The bungee ramp under an aircraft that waits for its launch.
pub fn draw_launcher(d: &Drone, terr: &Terrain) {
    if d.wing.phase != Phase::Held || d.wing.ramp == 0.0 {
        return;
    }
    let yaw = d.yaw();
    let turn = orient(yaw, d.wing.ramp, 0.0);
    let steel = Color::new(0.62, 0.64, 0.67, 1.0);
    let gl = || unsafe { get_internal_gl() }.quad_gl;
    let base = d.pos - turn * Vec3::Y * (size(d.class).belly + 0.03);
    gl().push_model_matrix(Mat4::from_rotation_translation(turn, base));
    for x in [-0.07f32, 0.07] {
        draw_cube(Vec3::new(x, 0.0, -0.45), Vec3::new(0.025, 0.025, 1.9), None, steel);
    }
    for z in [0.45f32, -0.3, -1.3] {
        draw_cube(Vec3::new(0.0, -0.012, z), Vec3::new(0.18, 0.02, 0.03), None, Color::new(0.9, 0.35, 0.1, 1.0));
    }
    gl().pop_model_matrix();
    for z in [0.45f32, -1.3] {
        for x in [-0.07f32, 0.07] {
            let p = base + turn * Vec3::new(x, 0.0, z);
            let h = p.y - terr.floor(p) + 0.05;
            if h > 0.05 {
                draw_cube(p - Vec3::Y * (h * 0.5), Vec3::new(0.025, h, 0.025), None, steel);
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A quad flight through gates, wind, ground and a wall, as numbers.
    fn quad_flight(class: usize, dt: f32) -> [f32; 10] {
        set_active_map_bounds(-1000.0, -1430.0, 2000.0, 2000.0);
        // (the course this was recorded on)
        let course = CourseProfile { family: 1, amp: 34.0, freq: 0.32, spacing: 30.0, y_base: 4.0, y_var: 3.0, corridor: 80.0, rough: 1.0, pit: 1.0 };
        let mut gates = build_gates(course_seed("QuarryValley", ""), &course);
        let t = Terrain { h: (0..161 * 161).map(|i| ((i % 161) as f32 * 0.7).sin() * 2.0 - 2.0).collect() };
        let mut d = Drone::new();
        d.on_pad = false;
        d.racing = true;
        d.pos = Vec3::new(0.0, 6.0, -10.0);
        let mut time = 0.0f32;
        for i in 0..(9.0 / dt) as usize {
            d.acro = time < 5.0;
            d.gust = gust_accel(time, 1.0, 1.0, d.pos.y);
            let (p, r, y) = ((time * 1.3).sin() * 0.2 - 0.06, (time * 0.9).cos() * 0.15, (time * 0.7).sin() * 0.3);
            let thr = if time < 6.0 { 0.52 } else { 0.2 };
            d.update(dt, p, r, y, thr, 1.0, [1.0; 3], &mut gates, &t, true, DRONE_SPECS[class]);
            d.collide_aabb_drone(Vec3::new(6.0, 5.0, -30.0), Vec3::new(3.0, 9.0, 3.0), DRONE_SPECS[class].vis_scale);
            time = (i + 1) as f32 * dt;
        }
        [d.pos.x, d.pos.y, d.pos.z, d.vel.x, d.vel.y, d.vel.z, d.rot.x, d.rot.w, d.soc, d.crashes as f32]
    }

    /// Beside a stone in the stadium a wing touches it, and the way out of that
    /// led into the stone.
    #[test]
    fn is_not_pushed_from_one_stone_into_another() {
        let _w = phys_tests::load("ValleyStadium", None);
        let mut moved = 0;
        for k in 0..72 {
            let mut d = Drone::new();
            d.class = 12;
            d.pos = Vec3::new(48.351093, -0.0388, -17.271141);
            d.wing.prev = d.pos;
            d.rot = orient(k as f32 * 5f32.to_radians(), 0.055, 0.0);
            assert!(!places::solid::is_solid(d.pos + Vec3::Y * 0.05));
            collide_blocks(&mut d);
            moved += (d.pos != d.wing.prev) as u32;
            assert!(!places::solid::is_solid(d.pos + Vec3::Y * 0.05), "turned {k}: {}", d.pos);
        }
        places::leave();
        assert!(moved > 0);
    }

    /// Prints the table of `quads_fly_exactly_as_before` after a wanted change
    /// of the quads' physics.
    #[test]
    #[ignore = "recorder"]
    fn record_quad_flights() {
        for class in [0, 3, 5, 6, 8] {
            for hz in [60.0, 144.0] {
                println!("            ({class}, {hz:.1}, {:?}),", quad_flight(class, 1.0 / hz));
            }
        }
    }

    /// recorded before the wings were added, and again with each wanted change
    /// of the quads' physics
    #[test]
    fn quads_fly_exactly_as_before() {
        const WAS: [(usize, f32, [f32; 10]); 10] = [
            (0, 60.0, [-0.0010514832, -3.023764, -0.051139753, -0.006575173, -0.049046926, 0.0025457516, 0.013454996, 0.8542654, 0.992034, 2.0]),
            (0, 144.0, [-0.0079616, -3.0243976, -0.055170693, -0.0040840143, -0.032164294, 0.0012950329, 0.010243731, 0.87110025, 0.9920214, 2.0]),
            (3, 60.0, [0.0015476926, -3.0037353, -0.14467493, -0.0063640526, -0.055895247, -0.009412877, -0.0012084176, 0.6881816, 0.9930167, 2.0]),
            (3, 144.0, [0.0019344748, -3.0042615, -0.14075074, -0.008230734, -0.05509356, -0.0067767603, 0.00019347228, 0.70190364, 0.9930008, 2.0]),
            (5, 60.0, [0.12377462, -2.9507687, -0.4034751, -0.016226768, -0.05920749, -0.0032336763, -0.01018682, 0.53796124, 0.9697563, 2.0]),
            (5, 144.0, [0.11724176, -2.9521725, -0.4015627, -0.013464585, -0.06129955, 0.004301245, -0.008542454, 0.53876513, 0.9696978, 2.0]),
            (6, 60.0, [-5.7290277, -3.3721344, -5.035655, -0.020494577, -0.11469, 0.014044347, 0.0102078505, 0.8567887, 0.95844764, 1.0]),
            (6, 144.0, [-5.922231, -3.3873823, -5.091295, -0.014616296, -0.113924235, 0.0019495585, 0.016498417, 0.8694772, 0.9583702, 1.0]),
            (8, 60.0, [-2.3963025, -3.092217, -3.0998375, -0.027164632, -0.17392299, 0.007828848, 0.012354946, 0.8483961, 0.93085325, 1.0]),
            (8, 144.0, [-2.4823759, -3.0985303, -3.190398, -0.022535305, -0.1477813, -0.0028904204, 0.016839087, 0.7789312, 0.9311036, 1.0]),
        ];
        for (class, hz, was) in WAS {
            let now = quad_flight(class, 1.0 / hz);
            assert!(now.iter().zip(was).all(|(a, b)| (a - b).abs() < 0.01), "class {class} at {hz} Hz: {now:?} was {was:?}");
        }
    }

    const CLASSES: std::ops::Range<usize> = FIRST_WING..WING_END;

    pub(crate) fn eff(c: usize) -> DroneSpec {
        effective_drone_spec(DRONE_SPECS[c], build_for(c, DroneBuild::default()))
    }
    pub(crate) fn flat() -> Terrain {
        set_active_map_bounds(-1000.0, -1430.0, 2000.0, 2000.0);
        Terrain { h: vec![0.0; 161 * 161] }
    }
    /// flying level along -Z at `v`, 150 m up
    pub(crate) fn flying(c: usize, v: f32) -> Drone {
        let mut d = Drone::new();
        let e = eff(c);
        d.class = c;
        d.on_pad = false;
        d.pos = Vec3::new(0.0, 150.0, 0.0);
        d.vel = Vec3::new(0.0, 0.0, -v);
        d.wing.phase = Phase::Air;
        d.wing.vs = figures(c, &e).stall;
        d.wing.prev = d.pos;
        d.rot = orient(0.0, alpha_for(wing(c), e.mass, 1.0, v), 0.0);
        d
    }
    /// The stick for a climb as steep as the launch.
    pub(crate) fn climb(d: &Drone) -> f32 {
        (d.wing.ramp / CLIMB_MAX).max(0.1)
    }

    pub(crate) fn step(d: &mut Drone, dt: f32, [p, r, y, t]: [f32; 4], gates: &mut [Gate], terr: &Terrain, wind: f32) {
        d.soc = 1.0;
        d.batt_mah = 1e6;
        d.update(dt, p, r, y, t, wind, [1.0; 3], gates, terr, true, eff(d.class));
    }

    fn level(c: usize, thr: f32, secs: f32) -> Drone {
        let t = flat();
        let mut d = flying(c, figures(c, &eff(c)).cruise);
        d.acro = false;
        d.rpm = RPM_FULL * thr;
        for _ in 0..(secs * 60.0) as usize {
            step(&mut d, 1.0 / 60.0, [0.0, 0.0, 0.0, thr], &mut [], &t, 0.0);
            if d.pos.y < 50.0 {
                d.pos.y += 100.0;
                d.wing.prev = d.pos;
            }
        }
        d
    }

    #[test]
    fn cruises_in_trim_and_tops_out_as_advertised() {
        for c in CLASSES {
            let f = figures(c, &eff(c));
            let d = level(c, 0.6, 25.0);
            assert!(d.vel.y.abs() < 0.1 && d.elev.abs() < 0.2 && d.ail.abs() < 0.02 && d.wing.stall < 0.01, "{c}: vy {} elev {}", d.vel.y, d.elev);
            assert!(d.wing.air > f.stall * 1.3, "{c}: {} m/s", d.wing.air);
            let top = level(c, 1.0, 25.0).wing.air;
            assert!((top / f.top - 1.0).abs() < 0.06, "{c}: {top} m/s, menu says {}", f.top);
        }
    }

    #[test]
    fn glides_with_the_motor_off() {
        let ratio = |c| {
            let d = level(c, 0.0, 25.0);
            d.vel.x.hypot(d.vel.z) / -d.vel.y
        };
        for c in CLASSES {
            let (r, says) = (ratio(c), figures(c, &eff(c)).glide);
            assert!(r > 5.0 && r <= says * 1.05 && r > says * 0.8, "{c}: {r}, menu says {says}");
        }
        assert!(ratio(FIRST_WING + 2) > 1.2 * ratio(FIRST_WING + 1));
        assert!(ratio(FIRST_WING + 3) < ratio(FIRST_WING));
    }

    #[test]
    fn stalls_when_slow_and_recovers() {
        let t = flat();
        for c in CLASSES {
            let vs = figures(c, &eff(c)).stall;
            let mut d = flying(c, vs * 1.7);
            let (mut stall, mut slow, mut early) = (0.0f32, f32::MAX, 0.0f32);
            // motor off, nose held up
            for _ in 0..60 * 5 {
                let p = ((0.45 - d.euler().0) * 0.4).clamp(-0.3, 0.6);
                step(&mut d, 1.0 / 60.0, [p, 0.0, 0.0, 0.0], &mut [], &t, 0.0);
                if d.wing.air > vs * 1.3 && d.vel.y.abs() < 1.0 {
                    early = early.max(d.wing.stall);
                }
                stall = stall.max(d.wing.stall);
                slow = slow.min(d.wing.air);
            }
            assert!(stall > 0.5 && slow < vs, "{c}: stall {stall} at {slow} m/s of {vs}");
            assert!(early < 0.3, "{c}: stalled {early} well above stall speed");
            // stick released, power on
            let y = d.pos.y;
            let mut low = y;
            for _ in 0..60 * 5 {
                step(&mut d, 1.0 / 60.0, [0.0, 0.0, 0.0, 0.7], &mut [], &t, 0.0);
                low = low.min(d.pos.y);
            }
            assert!(d.wing.stall < 0.05 && d.wing.air > vs, "{c}: still stalled at {} m/s", d.wing.air);
            assert!(y - low < 25.0, "{c}: lost {} m", y - low);
            assert_eq!(d.crashes, 0);
        }
    }

    #[test]
    fn a_full_pull_mushes_but_never_flips() {
        let t = flat();
        for c in CLASSES {
            let mut d = flying(c, figures(c, &eff(c)).cruise);
            let (mut stall, mut a) = (0.0f32, 0.0f32);
            for _ in 0..75 {
                step(&mut d, 1.0 / 60.0, [1.0, 0.0, 0.0, 0.6], &mut [], &t, 0.0);
                stall = stall.max(d.wing.stall);
                a = a.max(d.wing.alpha);
            }
            assert!(stall > 0.4 && a < 0.6, "{c}: stall {stall} alpha {a}");
        }
    }

    #[test]
    fn surfaces_bite_harder_with_speed_and_point_the_right_way() {
        let t = flat();
        for c in CLASSES {
            let rate = |v: f32| {
                let mut d = flying(c, v);
                for _ in 0..15 {
                    step(&mut d, 1.0 / 60.0, [0.0, 1.0, 0.0, 0.0], &mut [], &t, 0.0);
                }
                assert!(d.ail > 0.5 && (d.rot * Vec3::X).y < 0.0, "{c}: not rolling right");
                -d.wing.w.z
            };
            let f = figures(c, &eff(c));
            assert!(rate(f.stall * 1.2) < 0.75 * rate(f.stall * 2.2), "{c}");
            let mut d = flying(c, f.cruise);
            step(&mut d, 1.0 / 60.0, [1.0, 0.0, -1.0, 0.5], &mut [], &t, 0.0);
            assert!(d.elev > 0.1, "{c}: elev {}", d.elev);
            assert!(d.rud > 0.1, "{c}: rud {}", d.rud);
        }
    }

    #[test]
    fn turns_are_coordinated_and_wider_when_fast() {
        let t = flat();
        for c in CLASSES {
            let f = figures(c, &eff(c));
            let turn = |thr: f32| {
                let mut d = flying(c, f.cruise);
                d.acro = false;
                let (mut lo, mut hi) = (f32::MAX, f32::MIN);
                for i in 0..60 * 12 {
                    step(&mut d, 1.0 / 60.0, [0.0, 1.0, 0.0, thr], &mut [], &t, 0.0);
                    if i > 300 {
                        lo = lo.min(d.pos.x);
                        hi = hi.max(d.pos.x);
                    }
                }
                let slip = ((d.rot.conjugate() * d.vel).x / d.vel.length()).asin().to_degrees();
                assert!(slip.abs() < 6.0, "{c}: slips {slip} deg");
                assert!(d.pos.y > 135.0, "{c}: sank to {}", d.pos.y);
                (hi - lo) / 2.0
            };
            let (slow, fast) = (turn(0.6), turn(1.0));
            println!("{c}: turn radius {slow:.0} m at 60 % throttle, {fast:.0} m at full");
            assert!(slow > f.turn * 0.8 && slow < 40.0 && fast > slow, "{c}: {slow} m, {fast} m, tightest {}", f.turn);
        }
    }

    #[test]
    fn random_sticks_never_blow_up() {
        let t = flat();
        for c in CLASSES {
            let f = figures(c, &eff(c));
            for hz in [240.0, 60.0, 20.0] {
                let mut d = flying(c, f.cruise);
                let mut seed = 7u32 + c as u32;
                let mut rnd = || {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    (seed >> 8) as f32 / (1u32 << 23) as f32 - 1.0
                };
                let (mut st, mut top) = ([0.0; 4], 0.0f32);
                for i in 0..(60.0 * hz) as usize {
                    if i % (hz as usize / 5) == 0 {
                        st = [rnd() * 1.5, rnd() * 1.5, rnd() * 1.5, rnd().abs()].map(|v| v.clamp(-1.0, 1.0));
                        d.acro = rnd() > -0.4;
                        d.gust = Vec3::new(rnd(), rnd(), rnd()) * 3.0;
                    }
                    let e0 = d.vel.length_squared() * 0.5 + G * d.pos.y;
                    step(&mut d, 1.0 / hz, st, &mut [], &t, 2.0);
                    assert!(d.pos.is_finite() && d.vel.is_finite() && d.rot.is_finite() && d.wing.w.is_finite(), "{c} at {hz} Hz, step {i}");
                    assert!(d.wing.w.length() < 40.0, "{c}: spins at {}", d.wing.w);
                    if d.crash_t <= 0.0 && d.pos.y > 20.0 {
                        top = top.max(d.vel.length());
                        let gain = (d.vel.length_squared() * 0.5 + G * d.pos.y - e0) * hz;
                        assert!(gain < 1500.0, "{c}: gains {gain} W/kg");
                    }
                    if d.pos.y < 40.0 {
                        d.pos.y += 100.0;
                        d.wing.prev = d.pos;
                    }
                }
                assert!(top < f.top * 2.0 + 15.0, "{c} at {hz} Hz: {top} m/s");
            }
        }
    }

    #[test]
    fn frame_rate_hardly_matters() {
        let t = flat();
        for c in CLASSES {
            let run = |hz: f32| {
                let mut d = flying(c, figures(c, &eff(c)).cruise);
                d.acro = false;
                for i in 0..(6.0 * hz) as usize {
                    let s = i as f32 / hz;
                    step(&mut d, 1.0 / hz, [0.2, if (s as usize).is_multiple_of(2) { 0.5 } else { -0.5 }, 0.0, 0.7], &mut [], &t, 0.0);
                }
                d.pos
            };
            let fine = run(240.0);
            let far = (fine - Vec3::new(0.0, 150.0, 0.0)).length();
            for hz in [120.0, 60.0, 20.0] {
                let off = (run(hz) - fine).length();
                assert!(off < far * 0.03 + 0.5, "{c} at {hz} Hz: {off} m off after {far} m");
            }
        }
    }

    /// Down onto flat ground at `vy` with some bank and pitch.
    fn land(c: usize, k: f32, vy: f32, pitch: f32, bank: f32) -> Drone {
        let t = flat();
        let mut d = flying(c, figures(c, &eff(c)).stall * k);
        d.acro = bank != 0.0;
        d.pos.y = 1.2;
        d.vel.y = -vy;
        d.rot = orient(0.0, pitch, bank);
        d.wing.prev = d.pos;
        d.rpm = 0.0;
        d.thr_cmd = 0.0;
        for _ in 0..60 * 10 {
            step(&mut d, 1.0 / 60.0, [0.0; 4], &mut [], &t, 0.0);
            if d.crashes > 0 {
                break;
            }
        }
        d
    }

    #[test]
    fn belly_landings_hold_and_hard_ones_do_not() {
        for c in CLASSES {
            let d = land(c, 1.35, 0.8, 0.08, 0.0);
            assert!(d.crashes == 0 && d.vel.length() < 0.5, "{c}: {} crashes, {} m/s", d.crashes, d.vel.length());
            assert_eq!(land(c, 2.0, 12.0, -0.9, 0.0).crashes, 1, "{c}: nose first");
            assert_eq!(land(c, 1.6, 3.0, 0.0, 1.3).crashes, 1, "{c}: wing tip first");
        }
    }

    #[test]
    fn wing_tips_hit_what_the_body_clears() {
        let t = flat();
        for c in CLASSES {
            let fly = |gap: f32| {
                let mut d = flying(c, 20.0);
                d.acro = false;
                for _ in 0..60 {
                    step(&mut d, 1.0 / 60.0, [0.0, 0.0, 0.0, 0.6], &mut [], &t, 0.0);
                    d.collide_aabb_drone(Vec3::new(1.0 + gap, 150.0, -10.0), Vec3::new(1.0, 5.0, 0.5), 1.0);
                }
                d.crashes
            };
            assert_eq!(fly(size(c).half + 0.1), 0, "{c}: clear of the wall");
            assert_eq!(fly(size(c).half - 0.1), 1, "{c}: wing tip into the wall");
            assert_eq!(fly(-1.0), 1, "{c}: nose into the wall");
        }
    }

    /// Acro, sticks let go: bank after `secs`, height lost, highest and
    /// lowest airspeed in stall speeds, climb or sink at the end.
    fn hands_off(c: usize, bank: f32, pitch: f32, secs: f32) -> [f32; 5] {
        let t = flat();
        let vs = figures(c, &eff(c)).stall;
        let mut d = flying(c, figures(c, &eff(c)).cruise);
        d.rot = orient(0.0, pitch, bank);
        d.rpm = RPM_FULL * 0.6;
        let (mut low, mut fast, mut slow) = (d.pos.y, 0.0f32, f32::MAX);
        for _ in 0..(secs * 60.0) as usize {
            step(&mut d, 1.0 / 60.0, [0.0, 0.0, 0.0, 0.55], &mut [], &t, 0.0);
            low = low.min(d.pos.y);
            fast = fast.max(d.wing.air / vs);
            slow = slow.min(d.wing.air / vs);
            if d.crash_t > 0.0 || d.pos.y < 2.0 {
                break;
            }
        }
        [d.euler().1.to_degrees().abs(), 150.0 - low, fast, slow, d.wing.vario.abs()]
    }

    /// Power off in acro, the stick held back until it stalls and for two
    /// more seconds, then let go: most bank, height lost, highest alpha.
    fn deep_stall(c: usize) -> [f32; 3] {
        let t = flat();
        let mut d = flying(c, figures(c, &eff(c)).stall * 1.4);
        d.gust = Vec3::new(0.6, 0.0, 0.0);
        let (mut bank, mut alpha, mut since, mut y, mut low) = (0.0f32, 0.0f32, 0.0, 0.0, f32::MAX);
        while since < 6.0 {
            let p = if since < 2.0 { 0.5 } else { 0.0 };
            step(&mut d, 1.0 / 60.0, [p, 0.0, 0.0, if since < 2.0 { 0.0 } else { 0.7 }], &mut [], &t, 1.0);
            if d.wing.stall > 0.5 || since > 0.0 {
                y = if since == 0.0 { d.pos.y } else { y };
                since += 1.0 / 60.0;
                low = low.min(d.pos.y);
                bank = bank.max(d.euler().1.abs());
                alpha = alpha.max(d.wing.alpha);
            }
        }
        [bank.to_degrees(), y - low, alpha.to_degrees()]
    }

    #[test]
    fn the_trainer_looks_after_itself() {
        for c in CLASSES {
            let f = figures(c, &eff(c));
            let (h, dive, s) = (hands_off(c, 0.8, 0.0, 15.0), hands_off(c, 0.5, -0.5, 15.0), deep_stall(c));
            println!("{:<24} stall {:.1} cruise {:.1} top {:.1} m/s glide {:.1} turn {:.1} m | 46 deg bank, hands off: {h:.1?} | dive: {dive:.1?} | stall: {s:.1?}", net::short_class(c), f.stall, f.cruise, f.top, f.glide, f.turn);
            if wing(c).calm {
                for r in [h, dive] {
                    assert!(r[0] < 6.0 && r[1] < 35.0 && r[3] > 1.0 && r[4] < 2.5, "{c}: {r:?}");
                }
                assert!(s[0] < 15.0 && s[1] < 20.0, "{c}: {s:?}");
            }
        }
    }

    #[test]
    fn wheels_roll_off_after_waiting() {
        for c in CLASSES.filter(|&c| wing(c).wheels) {
            rolls_off(c);
        }
    }

    fn rolls_off(c: usize) {
        let t = flat();
        let mut d = Drone::new();
        d.class = c;
        d.acro = false;
        d.on_pad = false;
        d.pos = Vec3::new(0.0, 0.06, 0.0);
        let mut run = 0.0;
        for i in 0..60 * 8 {
            prepare(&mut d, &Scene { gates: &[], terr: &t, landmarks: &[], structs: &[], obstacles: &[] });
            // the throttle opens as slowly as on the keyboard
            let thr = ((i as f32 / 60.0 - 3.0) * 0.8).clamp(0.0, 0.8);
            step(&mut d, 1.0 / 60.0, [0.5, 0.0, 0.0, thr], &mut [], &t, 1.0);
            if d.pos.y < 0.6 {
                run = d.pos.z.abs();
            }
            assert!(d.wing.phase == Phase::Air, "back on the launcher after {i} frames");
        }
        assert!(d.crashes == 0 && d.pos.y > 8.0 && run < 25.0, "{} crashes, {} m up, {run} m on the ground", d.crashes, d.pos.y);
        println!("{c}: off the ground after {run:.0} m");
    }

    #[test]
    fn slides_to_a_stop_on_a_roof_and_can_leave_again() {
        let t = flat();
        for c in CLASSES {
            for dt in [1.0 / 144.0, 1.0 / 60.0, 1.0 / 30.0] {
                let mut d = flying(c, figures(c, &eff(c)).stall * 1.35);
                d.acro = false;
                let (roof, h) = (Vec3::new(0.0, 100.0, -60.0), Vec3::new(8.0, 5.0, 70.0));
                d.pos = Vec3::new(0.0, 106.0, 5.0);
                d.wing.prev = d.pos;
                d.rpm = 0.0;
                let mut near = 0.0f32;
                for i in 0..(12.0 / dt) as usize {
                    step(&mut d, dt, [0.0; 4], &mut [], &t, 0.0);
                    d.collide_aabb_drone(roof, h, 1.0);
                    if i as f32 * dt < 1.5 {
                        near = d.pos.z;
                    }
                }
                assert!(d.crashes == 0 && d.vel.length() < 0.5 && d.pos.y > 104.9, "{c} at {dt}: {} crashes, {} m/s at {}", d.crashes, d.vel.length(), d.pos);
                assert!(near < 0.0 && (d.wing.phase == Phase::Held || wing(c).wheels), "{c}: stuck at {near} or not ready: {:?}", d.wing.phase);
            }
        }
    }

    #[test]
    fn blocks_are_ground_and_walls() {
        let mut gates = [];
        let (t, ..) = voxel::enter(&mut gates);
        // a flat stretch and a wall somewhere on the map
        let top = |x: f32, z: f32| voxel::height(x, z).unwrap();
        let (_, _, sx, sz) = active_map_bounds();
        let (ox, oz, ..) = active_map_bounds();
        let spots = || (20..sx as i32 - 20).step_by(3).flat_map(move |x| (60..sz as i32 - 60).step_by(5).map(move |z| (ox + x as f32 + 0.5, oz + z as f32 + 0.5)));
        let flat_way = |x: f32, z: f32, n: i32| (0..n).all(|k| (-2..=2).all(|i| top(x + i as f32, z - k as f32) == top(x, z))) && top(x, z) > voxel::WATER_TOP;
        let (fx, fz) = spots().find(|&(x, z)| flat_way(x, z, 48)).expect("48 m of level ground");
        let (wx, wz) = spots().find(|&(x, z)| flat_way(x, z, 12) && (-2..=2).all(|i| top(x + i as f32, z - 12.0) >= top(x, z) + 4.0)).expect("a wall");
        for c in CLASSES {
            // slow enough that the glider doesn't float past the 48 m
            let mut d = flying(c, figures(c, &eff(c)).stall * 1.2);
            d.acro = false;
            d.pos = Vec3::new(fx, top(fx, fz) + size(c).belly + 0.1, fz);
            d.wing.prev = d.pos;
            d.rpm = 0.0;
            for _ in 0..60 * 10 {
                step(&mut d, 1.0 / 60.0, [0.0; 4], &mut [], &t, 0.0);
                d.collide_blocks(Vec3::ZERO, 1.0);
            }
            assert!(d.crashes == 0 && d.vel.length() < 0.5, "{c}: landing: {} crashes, {} m/s", d.crashes, d.vel.length());
            assert!((d.pos.y - t.floor(d.pos)).abs() < 0.8 && d.pos.z < fz - 3.0, "{c}: {} from {fz}", d.pos);
            // into the wall
            for hz in [60.0, 20.0] {
                let mut d = flying(c, 20.0);
                d.pos = Vec3::new(wx, top(wx, wz) + 1.8, wz);
                d.wing.prev = d.pos;
                for _ in 0..hz as usize {
                    step(&mut d, 1.0 / hz, [0.0, 0.0, 0.0, 0.6], &mut [], &t, 0.0);
                    d.collide_blocks(Vec3::ZERO, 1.0);
                    assert!(d.pos.z > wz - 12.5, "{c}: through the wall at {}", d.pos);
                }
                assert_eq!(d.crashes, 1, "{c} at {hz} Hz: wall");
            }
        }
        voxel::leave();
    }

    #[test]
    fn comes_home_and_circles() {
        let t = flat();
        for c in CLASSES {
            let mut d = flying(c, figures(c, &eff(c)).cruise);
            d.acro = false;
            d.pos = Vec3::new(150.0, 15.0, -200.0);
            d.wing.prev = d.pos;
            let mut leg = Rth::Climb;
            for i in 0..60 * 80 {
                let (next, cmd) = rth_step(leg, &d, Vec3::ZERO, &t);
                leg = next;
                step(&mut d, 1.0 / 60.0, cmd, &mut [], &t, 1.0);
                if i > 60 * 50 {
                    let r = d.pos.x.hypot(d.pos.z);
                    assert!(matches!(leg, Rth::Hold(_)) && r < 90.0, "{c}: {r} m from home");
                    assert!((d.pos.y - RTH_ALT).abs() < 10.0, "{c}: {} m up", d.pos.y);
                }
            }
            assert_eq!(d.crashes, 0);
        }
    }

    #[test]
    fn records_stay_apart() {
        assert_eq!(record_key("A/B", 0), "A/B");
        let k = record_key("A/B", FIRST_WING);
        assert_ne!(k, "A/B");
        assert_eq!(record_course(&k), ("A/B", true));
        assert_eq!(record_course("A/B"), ("A/B", false));
    }

    /// A world as the game builds it: ground, pad, buildings and trees.
    pub(crate) fn world(name: &str, course: &str) -> (Palette, Vec<Gate>, Terrain, Vec<Landmark>, Vec<Prop>, Vec<Obstacle>) {
        let mut pal = palette_for(name);
        pal.open = course == "FREESTYLE";
        pal.seed = course_seed(name, course);
        let mut gates = if pal.open {
            Vec::new()
        } else {
            build_gates_for_course(name, course, pal.seed, &pal.course)
        };
        if name == voxel::WORLD {
            let (t, pad, yaw) = voxel::enter(&mut gates);
            set_active_pad(pad, yaw);
            return (pal, gates, t, vec![voxel::sea()], Vec::new(), Vec::new());
        }
        voxel::leave();
        if places::is(name) {
            let (_, t, marks, pad, yaw) = places::enter(name);
            set_active_pad(pad, yaw);
            let obs = places::obstacles().unwrap_or_default();
            return (pal, gates, t, marks, Vec::new(), obs);
        }
        places::leave();
        let tex = Texture2D::from_miniquad_texture(miniquad::TextureId::from_raw_id(miniquad::RawId::OpenGl(0)));
        let (mut g, _, mut t) = build_terrain(&tex, &tex, &pal);
        placement::settle_gates(&mut gates, &t);
        let (pad, yaw) = pad_for_world(&gates, &t);
        set_active_pad(pad, yaw);
        let mut lm = build_world_landmarks(&pal, &t, &gates, pad);
        let structs = if pal.open { build_freestyle(pal.seed, &pal, &t) } else { Vec::new() };
        nature::carve_lake(&mut t, &mut g, &mut lm, &structs, &pal, &gates, pad);
        let obs = build_world_obstacles(pal.seed, &pal, &t, &lm, &structs, &gates, pad);
        (pal, gates, t, lm, structs, obs)
    }

    pub(crate) fn bump_world(d: &mut Drone, lm: &[Landmark], structs: &[Prop], obs: &mut [Obstacle]) {
        for o in obs.iter_mut() {
            o.collide_drone(d, 1.0);
        }
        for s in structs {
            d.collide_aabb_drone(s.c, s.h, 1.0);
        }
        for l in lm.iter().filter(|l| !is_water(l)) {
            d.collide_aabb_drone(l.0, l.1 * 0.5, 1.0);
        }
    }

    struct Run {
        d: Drone,
        time: f32,
    }

    /// Launch and fly `pilot` on a course until it is finished or `cap` is up.
    fn fly_course(name: &str, course: &str, cap: f32, pilot: fn(&mut Drone, &[Gate], &Terrain) -> [f32; 4]) -> Vec<Run> {
        let (_, mut gates, t, lm, structs, mut obs) = world(name, course);
        let wt = water_rects(&lm);
        let dt = 1.0 / 60.0;
        CLASSES
            .map(|c| {
                let mut d = Drone::new();
                d.class = c;
                d.acro = false;
                place_on_pad(&mut d, &t);
                obs.iter_mut().for_each(|o| o.restore());
                let mut time = -0.5;
                while time < cap && !d.finished && (cap > 5.0 || d.crashes == 0) {
                    prepare(&mut d, &Scene { gates: &gates, terr: &t, landmarks: &lm, structs: &structs, obstacles: &obs });
                    d.on_pad = time < 0.0;
                    let cmd = if d.on_pad { [0.0; 4] } else { pilot(&mut d, &gates, &t) };
                    d.gust = gust_accel(time.max(0.0), 1.0, 1.0, 5.0);
                    step(&mut d, dt, cmd, &mut gates, &t, 1.0);
                    d.racing |= d.next > 0;
                    if nature::in_water(&wt, d.pos) {
                        d.drown();
                    }
                    if solid::active() {
                        d.collide_blocks(Vec3::ZERO, 1.0);
                    }
                    bump_world(&mut d, &lm, &structs, &mut obs);
                    time += dt;
                }
                Run { d, time }
            })
            .collect()
    }

    #[test]
    fn launches_from_the_pad_of_every_world() {
        let ws: Vec<WorldEntry> = serde_json::from_str(WORLDS_JSON).unwrap();
        for w in &ws {
            // the first race course too, up to where its first gate comes
            let courses = course_list(w);
            let race = courses.iter().find(|c| *c != "FREESTYLE").map(|c| (c.as_str(), 0.75));
            for (course, secs) in [("FREESTYLE", 1.6)].into_iter().chain(race) {
                for r in fly_course(&w.world, course, secs, |d, _, _| [(d.wing.ramp / CLIMB_MAX).max(0.1), 0.0, 0.0, 0.8]) {
                    let vs = r.d.wing.vs;
                    assert!(r.d.crashes == 0, "{} {course} {}: crashed after {:.1} s", w.world, r.d.class, r.time);
                    // (its wheels leave a level runway for single frames)
                    let low = r.d.wing.ground || (r.d.pos.y - active_pad().0.y).abs() < 0.3;
                    let rolling = low && wing(r.d.class).wheels && r.d.wing.air > 3.5;
                    assert!(r.d.wing.phase == Phase::Air && (r.d.wing.air > vs || rolling), "{} {course} {}: {} m/s", w.world, r.d.class, r.d.wing.air);
                }
            }
        }
    }

    /// PLANE_WORLD: what the demo plane makes of the races of a map.
    #[test]
    #[ignore]
    fn autopilot_on_races() {
        let world = std::env::var("PLANE_WORLD").unwrap_or("FrostDam".into());
        let ws: Vec<WorldEntry> = serde_json::from_str(WORLDS_JSON).unwrap();
        for c in &ws.iter().find(|w| w.world == world).unwrap().races {
            for r in fly_course(&world, c, 300.0, demo) {
                println!("{world}/{c} class {}: {}, gate {} after {:.0} s, {} crashes", r.d.class, if r.d.finished { "through" } else { "not through" }, r.d.next, r.time, r.d.crashes);
            }
        }
    }

    #[test]
    fn autopilot_completes_open_courses() {
        for (w, c) in [("QuarryWorks", "ValleyLoop")] {
            for r in fly_course(w, c, 200.0, demo) {
                println!("{w}/{c} class {}: {:.1} s, {} crashes", r.d.class, r.d.race_t, r.d.crashes);
                assert!(r.d.finished && r.d.crashes <= 1, "{w}/{c} class {}: gate {} after {:.0} s, {} crashes", r.d.class, r.d.next, r.time, r.d.crashes);
            }
        }
    }
}
