//! What turns a quad: four motors with their own speeds, the flight
//! controller that asks them for torque, and the body that has to be sped up
//! and stopped again. Angular rates are `Drone::spin` (body axes: x nose up,
//! y nose left, z left bank).
use super::*;

/// Radii of gyration of a quad of size 1 about its axes: the mass sits in the
/// stack and the battery, a third of it out in the motors.
pub const GYRATION: Vec3 = Vec3::new(0.066, 0.080, 0.060);
/// Torque of a propeller's drag over its thrust, in propeller radii: about 0.2,
/// and some more for what speeding it up adds.
const DRAG_ARM: f32 = 0.28;
/// Most thrust the flight controller shifts from one side to the other, as a
/// share of full thrust: with that a corner goes from idle to full.
const SHIFT: f32 = 0.5;
const SHIFT_YAW: f32 = 0.4;
/// what is left of that without throttle: one side can still rise a little
/// above idle
const SHIFT_IDLE: f32 = 0.002;
/// The motors are driven harder than needed to change speed this much faster
/// than they would by themselves, but not faster than that (s).
const PUSH: f32 = 8.0;
const FASTEST: f32 = 0.006;
/// rate loop: gain times that time; more overshoots
const RATE_GAIN: f32 = 0.38;
/// attitude loop of the angle mode, 1/s
const LEVEL_GAIN: f32 = 10.0;
/// the air slows the turning (1/s), more with the props pulling
const AIR: (f32, f32) = (0.5, 2.0);
/// airmode begins once the throttle was above this in the air
const AIRMODE_FROM: f32 = 0.2;
/// Where it stands: from the middle to the edge it tips over, and the height
/// of its weight above that, at size 1.
const FEET: f32 = 0.07;
pub const WEIGHT_H: f32 = 0.035;
/// lies flat within this (rad)
const FLAT: f32 = 0.035;
const GRIP: f32 = 0.5;
/// lying further over than this (cosine), the motors run backwards and flip it
pub const OVER: f32 = 0.35;
/// rad/s
const WHIRL: f32 = 30.0;
/// No somersault is faster than ten turns a second (flips in flight stay far
/// below): so 30 poses a second show the others and the server which way it turns.
const TUMBLE: f32 = 60.0;
const TURTLE_RATE: f32 = 5.0;

const IDLE: f32 = RPM_IDLE / RPM_FULL;

/// Which way more thrust of a motor turns the quad. Hubs as in
/// `prop_centers`: right rear, right front, left front, left rear.
const TURNS: [Vec3; 4] = [Vec3::new(-1.0, 1.0, 1.0), Vec3::new(1.0, -1.0, 1.0), Vec3::new(1.0, 1.0, -1.0), Vec3::new(-1.0, -1.0, -1.0)];

#[derive(Clone, Default)]
pub struct Motors {
    /// speeds, 0..1 of RPM_FULL
    pub u: [f32; 4],
    /// `Drone::rpm` as this left it: whoever sets that sets all motors
    seen: f32,
    /// the flight controller has airmode (all in the game do; tests compare),
    /// and whether it has come on in this flight
    pub airmode: bool,
    up: bool,
    /// what it stands or lies on (normal), the ground and anything else
    pub ground: Option<Vec3>,
    pub roof: Option<Vec3>,
    /// it stands on its feet, which do the rest (feet.rs)
    pub feet: bool,
    /// the motors run backwards to flip it over
    pub turtle: bool,
    /// a blow was heard just now: seconds until the next one is
    pub jolt: f32,
}

impl Motors {
    pub fn fastest(&self) -> f32 {
        self.u.into_iter().fold(0.0, f32::max)
    }

    /// mean of any power of the speeds
    fn mean(&self, f: impl Fn(f32) -> f32) -> f32 {
        self.u.iter().map(|&u| f(u)).sum::<f32>() * 0.25
    }

    /// what the battery sees, as a share of full power
    pub fn load(&self) -> f32 {
        self.mean(|u| u.powi(3))
    }
}

/// Angular acceleration (rad/s²) from all the thrust on one side, per axis.
fn grip_of(spec: &DroneSpec) -> Vec3 {
    let arm = QUAD_ARM * std::f32::consts::FRAC_1_SQRT_2;
    let lever = Vec3::new(arm, DRAG_ARM * PROP_R, arm) * spec.vis_scale;
    let k = GYRATION * spec.vis_scale;
    lever / (k * k) * (spec.max_thrust / spec.mass)
}

fn air_drag(u: f32) -> Vec3 {
    Vec3::new(1.0, 0.6, 1.0) * (AIR.0 + AIR.1 * u)
}

/// How high the middle of a quad of size 1 is when it stands on its feet or
/// on an edge of them; `c` is the cosine of the lean.
pub fn stand_height(c: f32) -> f32 {
    0.06 * c.abs() + 0.05 * (1.0 - c * c).max(0.0).sqrt()
}

/// Motor commands (0..1 of full speed) for a throttle speed `base` and shares
/// of thrust `shift` moved about each axis. Too much of it at the top lowers
/// the throttle; at the bottom the motors stay at idle and it gets less, or
/// with airmode the throttle is raised.
fn mix(base: f32, top: f32, shift: Vec3, airmode: bool) -> [f32; 4] {
    let mut d = TURNS.map(|t| t.dot(shift));
    let (lo, hi) = (d.iter().copied().fold(0.0, f32::min), d.iter().copied().fold(0.0, f32::max));
    let (bottom, top) = (IDLE * IDLE, top * top);
    let k = ((top - bottom) / (hi - lo).max(1e-6)).min(1.0);
    d = d.map(|d| d * k);
    let mut mid = (base * base).min(top - hi * k);
    if airmode {
        mid = mid.max(bottom - lo * k);
    }
    d.map(|d| (mid + d).clamp(bottom, top).sqrt())
}

impl Drone {
    /// Lies upside down and waits for a stick to flip it.
    pub fn on_its_back(&self) -> bool {
        let on = self.mot.ground.or(self.mot.roof);
        !is_wing(self.class) && self.crash_t <= 0.0 && !self.on_pad && on.is_some_and(|n| self.up().dot(n) < OVER)
    }

    /// The rates (rad/s) the pilot, or the angle mode, asks for.
    fn wanted_rates(&self, [pitch, roll, yaw]: [f32; 3], rate: [f32; 3], gain: f32) -> Vec3 {
        if self.acro {
            // expo and deadzone are in the sticks already
            return Vec3::new(
                stall_pitch_rate(pitch * rate[1], self.fwd().y),
                yaw * RATE_YAW * rate[2],
                -roll * RATE_ROLL * rate[0] - self.torque_roll,
            );
        }
        let back = self.rot.conjugate();
        let to = back * (orient(self.yaw(), pitch * ANGLE_MAX, roll * ANGLE_MAX) * Vec3::Y);
        // the shortest way; from upside down over the side
        let axis = Vec3::Y.cross(to);
        let lean = axis.length().atan2(to.y);
        let level = axis.normalize_or(Vec3::Z) * (lean * LEVEL_GAIN.min(gain / 3.0)).min(RATE_ROLL);
        level + back * Vec3::Y * (yaw * 220f32.to_radians()) - Vec3::Z * self.torque_roll
    }

    /// Flight controller, mixer and motors for one step.
    pub fn drive(&mut self, dt: f32, sticks: [f32; 3], rate: [f32; 3], spec: &DroneSpec) {
        // a tired pack (issue #89) can't reach full rpm and spools slower
        let (ceil, spool) = low_battery_limits(self.soc);
        let tau = spec.motor_spool * spool;
        if self.rpm != self.mot.seen {
            self.mot.u = [self.rpm / RPM_FULL; 4];
        }
        let live = self.armed && self.crash_t <= 0.0 && self.soc > 0.0 && !self.down.lock;
        let thr = self.thr_cmd;
        let on = self.mot.ground.or(self.mot.roof);
        let m = &mut self.mot;
        m.jolt -= dt;
        m.up = live && !self.on_pad && if on.is_some() { m.up && thr > 0.05 } else { m.up || thr > AIRMODE_FROM };
        let up = self.rot * Vec3::Y;
        let stick = Vec3::new(sticks[0], 0.0, -sticks[1]);
        m.turtle = live && !self.on_pad && on.is_some_and(|n| up.dot(n) < OVER) && stick.length() > 0.15;

        let base = power::rpm_target(thr, ceil) / RPM_FULL;
        let cmd = if !live {
            [0.0; 4]
        } else if m.turtle {
            // those that push the raised side up, backwards
            TURNS.map(|t| if t.dot(stick) < 0.0 { 0.45 } else { IDLE })
        } else if self.on_pad {
            [base; 4]
        } else {
            let top = power::rpm_target(1.0, ceil) / RPM_FULL;
            let quick = (tau / PUSH).max(FASTEST);
            let gain = RATE_GAIN / quick;
            let want = self.wanted_rates(sticks, rate, gain);
            let acc = (want - self.spin) * gain + want * air_drag(base);
            // with little throttle there is little to turn with
            let hover = 0.9 * power::hover_stick(spec, NOMINAL_V);
            let much = if self.mot.airmode && self.mot.up { 1.0 } else { (thr / hover).powi(2).clamp(SHIFT_IDLE, 1.0) };
            let most = Vec3::new(SHIFT, SHIFT_YAW, SHIFT) * much;
            let to = mix(base, top, (acc / grip_of(spec)).clamp(-most, most), self.mot.airmode && self.mot.up);
            // the difference between them is driven harder than the throttle
            let mean = |u: &[f32; 4]| u.iter().sum::<f32>() * 0.25;
            let (to0, u0, k) = (mean(&to), mean(&self.mot.u), tau / quick - 1.0);
            std::array::from_fn(|i| (to[i] + k * ((to[i] - to0) - (self.mot.u[i] - u0))).clamp(IDLE, top))
        };
        let ease = 1.0 - (-dt / tau).exp();
        let m = &mut self.mot;
        m.u.iter_mut().zip(cmd).for_each(|(u, c)| *u += (c - *u) * ease);
        self.rpm = m.mean(|u| u * u).sqrt() * RPM_FULL;
        m.seen = self.rpm;
    }

    /// Turn the body for one step. `props`: what damage leaves of the thrust.
    pub fn turn(&mut self, dt: f32, sticks: [f32; 3], props: f32, spec: &DroneSpec) {
        // (the same for every size, whatever its motors are rated for: this is
        // what the rates and the angle mode are tuned for)
        let full = grip_of(spec) * (props * (self.pack_v / NOMINAL_V).powi(2));
        let power = props * (self.pack_v / spec.rated_v).powi(2);
        let mut acc = Vec3::ZERO;
        for (t, u) in TURNS.iter().zip(self.mot.u) {
            acc += *t * (0.25 * u * u);
        }
        acc *= full;
        let mut thrust = spec.max_thrust / spec.mass * power * self.mot.mean(|u| u * u);
        if self.mot.turtle {
            // (a keyboard has weak sticks)
            let go = Vec3::new(sticks[0], 0.0, -sticks[1]).normalize_or_zero() * TURTLE_RATE;
            acc = ((go - self.spin.with_y(0.0)) * 200.0).clamp_length_max(2.5 * self.weight_turns(G, spec));
            thrust = 0.0;
        }
        // Euler: a body that isn't a ball swings its other axes along
        let k = GYRATION * GYRATION;
        acc -= self.spin.cross(k * self.spin) / k;
        let had = (k * self.spin).dot(self.spin);
        self.spin += acc * dt;
        // Steps this long give a wreck that whirls faster than any pilot turns
        // energy it hasn't got, more each time, without end.
        let has = (k * self.spin).dot(self.spin);
        if self.spin.length_squared() > WHIRL * WHIRL && has > had {
            self.spin *= (had / has).sqrt();
        }
        // (rocking down onto the feet may be quicker, that is over at once)
        if !self.is_upright() && self.spin.length_squared() > TUMBLE * TUMBLE {
            self.spin = self.spin.normalize() * TUMBLE;
        }
        self.spin *= (air_drag(self.rpm / RPM_FULL) * -dt).exp();

        let up = self.rot * Vec3::Y;
        if let Some(n) = self.mot.ground.or(self.mot.roof) {
            let weight = G * n.y - thrust * up.dot(n);
            if weight > 0.0 && !(self.mot.feet && self.is_upright()) {
                self.stand(dt, n, weight, spec);
            }
        }
        self.rot = (self.rot * Quat::from_scaled_axis(self.spin * dt)).normalize();
        if self.spin.length_squared() < 1e-8 {
            self.spin = Vec3::ZERO;
        }
    }

    /// Angular acceleration that a weight (m/s²) at the end of its feet makes.
    fn weight_turns(&self, weight: f32, spec: &DroneSpec) -> f32 {
        weight * FEET / (GYRATION.x * GYRATION.z * spec.vis_scale)
    }

    /// Standing or lying on something with normal `n`, pressed on it by
    /// `weight`: nothing turns that doesn't lift the weight over an edge.
    fn stand(&mut self, dt: f32, n: Vec3, weight: f32, spec: &DroneSpec) {
        let hold = self.weight_turns(weight, spec) * dt;
        // the ground's normal as the body sees it, and the side that is down
        let nb = self.rot.conjugate() * n;
        let down = if nb.y >= 0.0 { nb } else { -nb };
        let lean = nb.x.hypot(nb.z).atan2(nb.y);
        let less = |v: Vec3, by: f32| v * (1.0 - by / v.length().max(by).max(1e-9));
        let about = down * self.spin.dot(down);
        let mut over = self.spin - about;
        if lean < FLAT || lean > std::f32::consts::PI - FLAT {
            over = less(over * (-40.0 * dt).exp(), hold);
            if over == Vec3::ZERO {
                let align = Quat::from_rotation_arc(Vec3::Y, if nb.y >= 0.0 { nb } else { -nb });
                self.rot = self.rot.slerp((self.rot * align).normalize(), (6.0 * dt).min(1.0));
            }
        } else {
            // back onto its feet, or on over the edge
            let (s, c) = lean.sin_cos();
            over += Vec3::Y.cross(nb).normalize_or_zero() * (hold * (c - s * WEIGHT_H / FEET));
            over *= (-6.0 * dt).exp();
        }
        self.spin = over + less(about, GRIP * hold);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATES: [f32; 4] = [30.0, 60.0, 144.0, 240.0];

    fn flat() -> Terrain {
        voxel::leave();
        set_active_map_bounds(-1000.0, -1430.0, 2000.0, 2000.0);
        Terrain { h: vec![0.0; 161 * 161] }
    }
    fn hover(class: usize) -> f32 {
        let s = &DRONE_SPECS[class];
        power::hover_stick(s, 25.0)
    }
    fn quad(class: usize, y: f32, thr: f32) -> Drone {
        let mut d = Drone::new();
        (d.class, d.on_pad, d.pos) = (class, false, Vec3::new(300.0, y, 300.0));
        d.rpm = power::rpm_target(thr, 1.0);
        d
    }
    fn on_ground(class: usize) -> Drone {
        quad(class, 0.06 * DRONE_SPECS[class].vis_scale, 0.0)
    }
    /// sticks: pitch, roll, yaw, throttle
    fn fly(d: &mut Drone, t: &Terrain, hz: f32, secs: f32, mut sticks: impl FnMut(f32, &mut Drone) -> [f32; 4]) {
        for i in 0..(secs * hz).round() as usize {
            (d.soc, d.batt_mah) = (d.soc.min(1.0), 1e9);
            let [p, r, y, thr] = sticks(i as f32 / hz, d);
            d.update(1.0 / hz, p, r, y, thr, 0.0, [1.0; 3], &mut [], t, true, DRONE_SPECS[d.class]);
        }
    }
    /// Full stick about an axis (0 pitch, 1 yaw, 2 roll) from rest: time to
    /// 90 % of the rate asked for, and the highest rate within a second.
    fn respond(class: usize, axis: usize, thr: f32, airmode: bool) -> (f32, f32) {
        let t = flat();
        let mut d = quad(class, 100.0, thr);
        d.mot.airmode = airmode;
        d.mot.up = airmode;
        let full = [RATE_PITCH, RATE_YAW, RATE_ROLL][axis];
        let (mut when, mut most) = (f32::INFINITY, 0.0f32);
        fly(&mut d, &t, 480.0, 1.0, |s, d| {
            let w = d.spin[axis].abs();
            // pitch loses some of its rate on the way up (stall_pitch_rate)
            if axis == 0 { d.rot = Quat::IDENTITY; }
            most = most.max(w);
            if w >= 0.9 * full && when.is_infinite() { when = s; }
            let mut st = [0.0, 0.0, 0.0, thr];
            st[[0, 2, 1][axis]] = 1.0;
            st
        });
        (when * 1000.0, most.to_degrees())
    }

    /// Numbers for docs/pr/motors.jpg.
    #[test]
    #[ignore = "recorder"]
    fn motor_plot() {
        let t = flat();
        for i in 0..=40 {
            let thr = i as f32 / 40.0;
            let rate = |airmode: bool| {
                let mut d = quad(5, 100.0, thr);
                (d.mot.airmode, d.mot.up) = (airmode, airmode);
                fly(&mut d, &t, 480.0, 0.1, |_, _| [0.0, 1.0, 0.0, thr]);
                d.spin.z.abs().to_degrees()
            };
            println!("THR {thr} {} {}", rate(false), rate(true));
        }
        let mut d = quad(5, 100.0, hover(5));
        fly(&mut d, &t, 480.0, 0.7, |s, d| {
            println!("ROLL {s} {} {:?}", d.spin.z.to_degrees(), d.mot.u);
            [0.0, if (0.05..0.45).contains(&s) { 1.0 } else { 0.0 }, 0.0, hover(5)]
        });
    }

    /// `cargo test --release motor_table -- --ignored --nocapture`
    #[test]
    #[ignore = "table"]
    fn motor_table() {
        for air in [false, true] {
            for (axis, name) in ["pitch", "yaw", "roll"].iter().enumerate() {
                for c in QUADS {
                    let h = hover(c);
                    println!("STEP{} {name:5} class {c} hover {:2.0} %: {}", if air { " airmode" } else { "" }, h * 100.0, [0.0, 0.1, 0.25, h, 1.0].map(|t| {
                        let (ms, top) = respond(c, axis, t, air);
                        format!("{:3.0} %: {ms:4.0} ms {top:4.0} deg/s", t * 100.0)
                    }).join("  "));
                }
            }
        }
    }

    fn slope(k: f32) -> Terrain {
        voxel::leave();
        set_active_map_bounds(-1000.0, -1430.0, 2000.0, 2000.0);
        Terrain { h: (0..161 * 161).map(|i| (i % 161) as f32 * 12.5 * k).collect() }
    }
    fn lean(d: &Drone) -> f32 {
        d.up().angle_between(Vec3::Y).to_degrees()
    }

    #[test]
    fn authority_grows_with_the_throttle() {
        for c in QUADS {
            for axis in 0..3 {
                let full = [RATE_PITCH, RATE_YAW, RATE_ROLL][axis].to_degrees();
                let idle = respond(c, axis, 0.0, false).1 / full;
                assert!(idle > 0.001 && idle < 0.15, "class {c} axis {axis}: idling motors turn almost nothing, {idle}");
                let mut last = f32::INFINITY;
                // the angle turned in the first 150 ms would do as well
                for t in [0.15, 0.3, 0.6, 0.9, 1.0].map(|k| k * hover(c)) {
                    let (ms, _) = respond(c, axis, t, false);
                    assert!(ms <= last + 3.0, "class {c} axis {axis}: {ms} ms at {t}, {last} with less");
                    last = ms;
                }
                let (h, w) = (respond(c, axis, hover(c), false), respond(c, axis, 1.0, false));
                let slow = [1.0, 4.5, 1.0][axis] * match c {
                    // the sizes that came later, 85 mm to 10", and the ultralights
                    WING_END.. => [40.0, 65.0, 65.0, 115.0, 170.0, 225.0, 45.0, 55.0, 60.0, 75.0][c - WING_END],
                    _ => [35.0, 35.0, 40.0, 45.0, 50.0, 80.0, 130.0, 140.0, 200.0][c],
                };
                assert!(h.0 < slow && w.0 < slow, "class {c} axis {axis}: {} ms in hover, {} ms at full throttle", h.0, w.0);
                assert!(h.1 > 0.97 * full && h.1 < 1.10 * full, "class {c} axis {axis}: {} deg/s", h.1);
                // airmode has all of it without throttle
                assert!(respond(c, axis, 0.0, true).0 < 1.6 * slow, "class {c} axis {axis}: airmode");
            }
        }
    }

    #[test]
    fn it_turns_on_by_its_momentum_when_the_throttle_is_cut() {
        let t = flat();
        for c in QUADS {
            for hz in RATES {
                let mut d = quad(c, 150.0, hover(c));
                fly(&mut d, &t, hz, 0.5, |_, _| [0.0, 1.0, 0.0, hover(c)]);
                assert!(d.spin.z < -0.9 * RATE_ROLL);
                // the stick held against it, but no throttle
                fly(&mut d, &t, hz, 0.4, |_, _| [0.0, -1.0, 0.0, 0.0]);
                let left = d.spin.z / -RATE_ROLL;
                assert!((0.4..0.95).contains(&left), "class {c} at {hz}: {left} of the rate is left");
                // and stops when the motors pull again
                fly(&mut d, &t, hz, 0.5, |_, _| [0.0, 0.0, 0.0, hover(c)]);
                assert!(d.spin.length() < 0.1, "class {c} at {hz}: {}", d.spin);
            }
        }
    }

    #[test]
    fn nothing_turns_on_the_ground_without_throttle() {
        for (t, name) in [(flat(), "flat"), (slope(0.25), "slope")] {
            for c in QUADS {
                for (acro, airmode) in [(true, false), (false, false), (true, true)] {
                    for hz in RATES {
                        let mut d = on_ground(c);
                        d.pos.y += t.height(300.0, 300.0);
                        (d.acro, d.mot.airmode) = (acro, airmode);
                        fly(&mut d, &t, hz, 1.0, |_, _| [0.0; 4]);
                        let n = t.normal(300.0, 300.0);
                        assert!(d.up().angle_between(n) < 0.06, "{name}, class {c}: settles on the ground, {}", d.up());
                        let (rot, pos) = (d.rot, d.pos);
                        fly(&mut d, &t, hz, 2.0, |s, _| {
                            let k = (s * 3.0) as usize % 3;
                            [[1.0, 0.0, -1.0][k], [0.0, 1.0, -1.0][k], [1.0, -1.0, 1.0][k], 0.0]
                        });
                        assert!(d.rot.angle_between(rot) < 0.02 && d.pos.distance(pos) < 0.01, "{name}, class {c} at {hz}: turned {} deg", d.rot.angle_between(rot).to_degrees());
                    }
                }
            }
        }
    }

    /// Some throttle lifts one side: it tips over the other, as a real one.
    #[test]
    fn it_tips_over_with_throttle_and_stick() {
        let t = flat();
        for c in QUADS {
            let run = |k: f32| {
                let mut d = on_ground(c);
                let mut most = 0.0f32;
                fly(&mut d, &t, 240.0, 0.8, |_, d| { most = most.max(lean(d)); [0.0, 1.0, 0.0, k * hover(c)] });
                most
            };
            assert!(run(0.25) < 3.0, "class {c}: too little throttle, {} deg", run(0.25));
            assert!(run(0.8) > 30.0, "class {c}: {} deg", run(0.8));
        }
    }

    #[test]
    fn upside_down_the_stick_flips_it_back() {
        let t = flat();
        for c in QUADS {
            for hz in RATES {
                for (p, r) in [(1.0, 0.0), (-KBD_SENS, 0.0), (0.0, 1.0), (0.0, -KBD_SENS)] {
                    for acro in [true, false] {
                        let mut d = quad(c, 0.3, 0.0);
                        d.rot = orient(0.3, 0.1, 3.0);
                        d.acro = acro;
                        fly(&mut d, &t, hz, 1.5, |_, _| [0.0; 4]);
                        assert!(lean(&d) > 170.0, "class {c}: lies on its back, {}", lean(&d));
                        let mut done = 0.0;
                        fly(&mut d, &t, hz, 2.5, |s, d| {
                            if lean(d) < 60.0 && done == 0.0 { done = s; }
                            if done > 0.0 { [0.0; 4] } else { [p, r, 0.0, 0.0] }
                        });
                        assert!(lean(&d) < 3.0 && d.crashes == 0 && done < 1.5, "class {c} at {hz}, {p} {r}: {} deg, over after {done} s", lean(&d));
                        if hz == 60.0 && acro { println!("class {c}, {p} {r}: over after {done:.2} s"); }
                    }
                }
            }
        }
    }

    #[test]
    fn no_control_disarmed_empty_or_crashed() {
        let t = flat();
        for c in QUADS {
            for k in 0..3 {
                let mut d = quad(c, 200.0, hover(c));
                d.mot.airmode = true;
                fly(&mut d, &t, 60.0, 0.2, |_, _| [0.0, 0.0, 0.0, hover(c)]);
                match k { 0 => d.armed = false, 1 => d.soc = 0.0, _ => d.crash_t = 5.0 }
                fly(&mut d, &t, 60.0, 0.6, |_, _| [0.0; 4]);
                let was = d.rot;
                fly(&mut d, &t, 60.0, 0.4, |_, _| [1.0, 1.0, 1.0, 1.0]);
                assert!(d.rot.angle_between(was) < 0.01, "class {c} case {k}: turned {}", d.rot.angle_between(was));
                assert!(d.mot.fastest() < 0.05);
            }
        }
    }

    #[test]
    fn turns_alike_at_every_frame_rate() {
        let t = flat();
        for c in QUADS {
            for acro in [true, false] {
                let run = |hz: f32| {
                    let mut d = quad(c, 150.0, hover(c));
                    d.acro = acro;
                    fly(&mut d, &t, hz, 3.0, |s, _| {
                        let k = (s * 2.0 + 1e-3) as usize;
                        [[0.3, 0.0, -0.4][k % 3], [0.0, 0.6, -0.5, 0.2][k % 4], [0.5, -0.5][k % 2], hover(c) * [1.0, 0.5, 1.8][k % 3]]
                    });
                    d.rot
                };
                let fine = run(1920.0);
                for hz in RATES {
                    let off = run(hz).angle_between(fine).to_degrees();
                    assert!(off < 6.0, "class {c} at {hz}, acro {acro}: {off} deg off");
                }
            }
        }
    }

    /// Full throttle leaves room to steer: the mixer takes it from the climb.
    #[test]
    fn full_throttle_keeps_the_attitude() {
        let t = flat();
        for c in QUADS {
            let m = mix(1.0, 1.0, Vec3::new(0.0, 0.0, 0.3), false);
            assert!(m[0] == 1.0 && m[2] < 0.7);
            let mut d = quad(c, 150.0, 1.0);
            d.acro = false;
            d.rot = orient(0.0, 0.5, -0.8);
            fly(&mut d, &t, 60.0, 1.2, |_, _| [0.0, 0.0, 0.0, 1.0]);
            assert!(lean(&d) < 2.0, "class {c}: {} deg", lean(&d));
            // and turning costs height
            let climb = |r: f32| {
                let mut d = quad(c, 150.0, 1.0);
                fly(&mut d, &t, 240.0, 0.03 + 0.5 * DRONE_SPECS[c].motor_spool, |_, _| [0.0, r, 0.0, 1.0]);
                d.mot.mean(|u| u * u)
            };
            assert!(climb(1.0) < 0.97 * climb(0.0), "class {c}");
        }
    }

    #[test]
    fn hovers_level_without_drift_or_shaking() {
        let t = flat();
        for c in QUADS {
            for acro in [true, false] {
                for hz in RATES {
                    let mut d = quad(c, 100.0, hover(c));
                    d.acro = acro;
                    let (mut out, mut most) = (0.0f32, 0.0f32);
                    // a nudge first
                    d.spin = Vec3::new(3.0, 1.0, -2.0);
                    fly(&mut d, &t, hz, 6.0, |s, d| {
                        if s > 2.5 {
                            most = most.max(d.spin.length());
                            out = out.max(lean(d));
                        }
                        (d.pos.y, d.vel) = (100.0, Vec3::ZERO);
                        [0.0, 0.0, 0.0, hover(c)]
                    });
                    // (the stall cue lets a nose that isn't level sink)
                    assert!(most < if acro { 0.05 } else { 0.005 }, "class {c} at {hz}: still turns at {most} rad/s");
                    assert!(acro || out < 0.2, "class {c} at {hz}: {out} deg");
                }
            }
        }
    }

    #[test]
    fn turning_costs_battery_and_damage_costs_turning() {
        let t = flat();
        let c = 5;
        let used = |r: f32| {
            let mut d = quad(c, 150.0, hover(c));
            d.soc = 0.9;
            for i in 0..120 {
                d.batt_mah = 1300.0;
                let r = if i / 12 % 2 == 0 { r } else { -r };
                d.update(1.0 / 60.0, 0.0, r, 0.0, hover(c), 0.0, [1.0; 3], &mut [], &t, true, DRONE_SPECS[c]);
            }
            0.9 - d.soc
        };
        assert!(used(1.0) > 1.2 * used(0.0), "{} {}", used(1.0), used(0.0));
        let turned = |soc: f32, damaged: bool| {
            let mut d = quad(c, 150.0, hover(c));
            (d.soc, d.damaged, d.pack_v) = (soc, damaged, power::rest_v(soc));
            fly(&mut d, &t, 240.0, 0.03, |_, _| [0.0, 1.0, 0.0, 1.0]);
            d.spin.z.abs()
        };
        let good = turned(1.0, false);
        assert!(turned(0.03, false) < 0.8 * good && turned(1.0, true) < good, "{} {} {good}", turned(0.03, false), turned(1.0, true));
    }
}
