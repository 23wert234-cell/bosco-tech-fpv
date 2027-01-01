//! The air around the rotors: ground and ceiling effect of every propeller,
//! sinking into one's own wash, lift from flying along, and the wash of the
//! other aircraft. Everything acts on the thrust of single propellers, so
//! that whatever reaches only some of them also tilts the quad.
use super::*;

const RHO: f32 = 1.225;
/// ground effect ends this many propeller radii up (0.6 % is left there)
const GE_REACH: f32 = 10.0;
/// Lift of the air that wells up under the body, measured on a quad:
/// Sanchez-Cuevas et al., "Characterization of the Aerodynamic Ground Effect
/// and Its Influence in Multirotor Control", 2017
const BODY_LIFT: f32 = 2.0;
/// ceiling effect: Jimenez-Cano et al., 2019; their second number is a
/// length, here in radii
const CEIL_K: (f32, f32) = (6.924, 0.3);
const CEIL_REACH: f32 = 4.0;
/// Close to the ground a fall is damped by up to this much per second below
/// this height (issue #88): a cushion for the player, larger than life.
const CUSHION: f32 = 2.5;
const CUSHION_H: f32 = 0.85;
/// Mean thrust lost in a full vortex ring. Real propellers of this size lose
/// 20 to 50 %; with that a beginner doesn't get out again.
const RING_LOSS: f32 = 0.15;
/// how much the thrust of one propeller goes up and down in dirty air; real
/// ones reach 0.12 to 0.2
const SHAKE: f32 = 0.10;
/// extra thrust from clean air when flying along (real: up to 0.1)
const ALONG: f32 = 0.03;
/// How much more of the pull at an edge or a slope gets through the flight
/// controller than of quick shaking: a real one holds the attitude against it
/// almost unnoticed, here it shall be felt.
const EDGE: f32 = 2.5;
/// a propeller stops pulling in a wind along its axis of this many hover
/// induced velocities, and the most that somebody else's wash takes away
const PITCH_SPEED: f32 = 2.4;
const WAKE_MOST: f32 = 0.25;
/// how far down a wash is felt, and how much wider than a real one it is
/// (others are drawn larger than life too)
const WAKE_REACH: f32 = 15.0;
const WAKE_WIDE: f32 = 1.6;

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Speed of the air through the rotors that carries `force` (N) in hover.
pub fn induced(force: f32, vis: f32) -> f32 {
    let r = PROP_R * vis;
    (force.max(0.0) / (8.0 * RHO * std::f32::consts::PI * r * r)).sqrt()
}

/// The air an aircraft pushes down, as others feel it: a round turbulent jet.
#[derive(Clone, Copy, Debug, Default)]
pub struct Wake {
    at: Vec3,
    dir: Vec3,
    /// speed right below the rotors, m/s
    speed: f32,
    /// root of the thrust over the air's density: what the jet slows down by
    push: f32,
    /// half its width at the rotors
    r: f32,
}

impl Wake {
    /// `rpm`: 0..1. Planes and parked aircraft leave none.
    pub fn of(class: usize, pos: Vec3, rot: Quat, vel: Vec3, rpm: f32) -> Option<Wake> {
        if is_wing(class) {
            return None;
        }
        let spec = &DRONE_SPECS[class];
        let force = (spec.max_thrust * (rpm * NOMINAL_V / spec.rated_v).powi(2)).min(2.0 * spec.mass * G);
        let vi = induced(force, spec.vis_scale);
        if vi < 1.5 {
            return None;
        }
        // flying along, it is left behind and spread over more air
        let v = vel.length() / vi;
        let thin = 1.0 / (1.0 + v * v).sqrt();
        Some(Wake {
            at: pos,
            dir: (rot * Vec3::NEG_Y * vi - vel).normalize_or(Vec3::NEG_Y),
            speed: 2.0 * vi * thin,
            push: (force / RHO).sqrt() * thin,
            r: (QUAD_ARM + PROP_R) * spec.vis_scale,
        })
    }

    pub fn of_drone(d: &Drone) -> Option<Wake> {
        if d.crash_t > 0.0 || d.on_pad { None } else { Wake::of(d.class, d.pos, d.rot, d.vel, d.rpm / RPM_FULL) }
    }

    fn reaches(&self, p: Vec3) -> bool {
        let s = (p - self.at).dot(self.dir);
        s > 0.0 && s < WAKE_REACH && (p - self.at - self.dir * s).length_squared() < 9.0
    }

    /// Velocity of the air at a point.
    fn wind(&self, p: Vec3) -> Vec3 {
        let s = (p - self.at).dot(self.dir);
        if s <= 0.2 || s >= WAKE_REACH {
            return Vec3::ZERO;
        }
        // centre line and half width of a round jet (Pope, Turbulent Flows)
        let mid = self.speed.min(6.8 * self.push / s);
        let half = (self.r + 0.094 * s) * WAKE_WIDE;
        let off = (p - self.at - self.dir * s).length_squared() / (half * half);
        let ends = smooth(0.2, 0.8, s) * (1.0 - smooth(0.6 * WAKE_REACH, WAKE_REACH, s));
        self.dir * (mid * ends * (-0.693 * off).exp())
    }
}

const BOXES: usize = 8;
const WAKES: usize = 3;

/// What an aircraft knows about the air and the surfaces around it.
#[derive(Clone, Default)]
pub struct Air {
    /// boxes above or below, highest top first
    boxes: [(Vec3, Vec3); BOXES],
    n: usize,
    /// surface of the water below
    water: Option<f32>,
    wakes: [Wake; WAKES],
    w: usize,
    /// how far the vortex ring has formed, and how dirty the air is: 0..1
    pub ring: f32,
    pub dirty: f32,
    clock: f32,
    /// body rates from uneven thrust that the flight controller lets through
    tilt: Vec3,
}

impl Air {
    /// Still air, as on the pad.
    pub fn calm(&mut self) {
        (self.ring, self.dirty, self.tilt) = (0.0, 0.0, Vec3::ZERO);
    }

    /// How many roofs a quad at `p` could touch within `near` below it.
    pub fn roofs(&self, p: Vec3, near: f32) -> usize {
        self.boxes[..self.n].iter().filter(|(c, h)| {
            let d = (p - *c).abs();
            d.x < h.x + near && d.z < h.z + near && (-near..near).contains(&(p.y - c.y - h.y))
        }).count()
    }

    /// Top of the highest roof under a point, or at most `step` above it.
    pub fn roof(&self, p: Vec3, step: f32) -> Option<f32> {
        let under = |&&(c, h): &&(Vec3, Vec3)| (p.x - c.x).abs() < h.x && (p.z - c.z).abs() < h.z && c.y + h.y < p.y + step;
        self.boxes[..self.n].iter().filter(under).map(|(c, h)| c.y + h.y).max_by(f32::total_cmp)
    }

    /// Call `f` with the height of `hub` over everything below a propeller of
    /// radius `r` and the share of it that is over that.
    fn below(&self, terr: &Terrain, hub: Vec3, r: f32, mut f: impl FnMut(f32, f32)) {
        if voxel::active() {
            // at most two columns each way
            let split = |v: f32| {
                let edge = (v + r).floor();
                let far = ((v + r - edge) / (2.0 * r)).clamp(0.0, 1.0);
                if far < 1.0 { [(edge - 1e-3, 1.0 - far), (edge + 1e-3, far)] } else { [(v, 1.0), (v, 0.0)] }
            };
            for (x, wx) in split(hub.x) {
                for (z, wz) in split(hub.z) {
                    let w = wx * wz;
                    if w > 0.0 {
                        let y = terr.floor(Vec3::new(x, hub.y, z));
                        f(hub.y - self.water.map_or(y, |t| t.max(y)), w);
                    }
                }
            }
            return;
        }
        let ground = terr.under(hub);
        let ground = self.water.map_or(ground, |t| t.max(ground));
        let mut left = 1.0;
        for (c, h) in &self.boxes[..self.n] {
            let top = c.y + h.y;
            if top > hub.y || top < ground {
                continue;
            }
            let w = cover(hub, r, *c, *h).min(left);
            if w > 0.0 {
                f(hub.y - top, w);
                left -= w;
            }
        }
        if left > 0.0 {
            f(hub.y - ground, left);
        }
    }

    /// The same for the gap to what is above: the strongest term only.
    fn above(&self, hub: Vec3, r: f32) -> f32 {
        let pull = |gap: f32, w: f32| {
            let z = gap.max(0.0) / r;
            w * (1.0 - smooth(0.7 * CEIL_REACH, CEIL_REACH, z)) / (CEIL_K.0 * (z + CEIL_K.1).powi(2))
        };
        if voxel::active() {
            return voxel::roof(hub, CEIL_REACH * r).map_or(0.0, |y| pull(y - hub.y, 1.0));
        }
        let roofs = self.boxes[..self.n].iter().filter(|(c, h)| c.y - h.y >= hub.y - 0.02);
        roofs.map(|(c, h)| pull(c.y - h.y - hub.y, cover(hub, r, *c, *h))).fold(0.0, f32::max)
    }
}

/// Share of a propeller that is over (or under) a box, taken as a square.
fn cover(p: Vec3, r: f32, c: Vec3, h: Vec3) -> f32 {
    let along = |d: f32, h: f32| ((h.min(d + r) - (-h).max(d - r)) / (2.0 * r)).clamp(0.0, 1.0);
    along(p.x - c.x, h.x) * along(p.z - c.z, h.z)
}

/// Ground effect by the method of images: what the mirror image of a
/// propeller `z` above a surface adds for itself, for each neighbour, for the
/// one across, and under the body. The thrust is 1 / (1 - sum) times that far
/// from the ground.
fn images(z: f32, r: f32, arm: f32) -> [f32; 4] {
    if !(0.0..GE_REACH * r).contains(&z) {
        return [0.0; 4];
    }
    let z = z.max(0.7 * r);
    let fade = 1.0 - smooth(0.6 * GE_REACH, GE_REACH, z / r);
    let near = 2.0 * arm * arm + 4.0 * z * z;
    let far = 4.0 * arm * arm + 4.0 * z * z;
    let k = fade * r * r * z;
    let across = k / (far * far.sqrt());
    [fade * (r / (4.0 * z)).powi(2), 0.5 * k / (near * near.sqrt()), 0.5 * across, 2.0 * BODY_LIFT * across]
}

impl Drone {
    /// Before each frame of flight: what is close and whose wash is about.
    pub fn feel(&mut self, dt: f32, boxes: impl Iterator<Item = (Vec3, Vec3)>, water: &[WaterRect], others: impl Iterator<Item = Wake>) {
        let vis = DRONE_SPECS[self.class].vis_scale;
        let way = self.vel.length() * dt + 0.1;
        let (wide, low, high) = if is_wing(self.class) {
            let span = wing::size(self.class).half * 2.0;
            (way, span + way, 0.0)
        } else {
            ((QUAD_ARM + PROP_R) * vis + way, ge_height(vis) + way, CEIL_REACH * PROP_R * vis + way)
        };
        let (p, a) = (self.pos, &mut self.air);
        a.water = water_surface(water, p).filter(|t| p.y > *t && p.y - t < low);
        a.n = 0;
        // height of the face that counts over or under us
        let off = |&(c, h): &(Vec3, Vec3)| if c.y + h.y <= p.y + 0.5 * way { p.y - c.y - h.y } else { c.y - h.y - p.y };
        for b in boxes {
            let d = (p - b.0).abs();
            if d.x > b.1.x + wide || d.z > b.1.z + wide || p.y - b.0.y - b.1.y > low || b.0.y - b.1.y - p.y > high {
                continue;
            }
            if a.n < BOXES {
                a.boxes[a.n] = b;
                a.n += 1;
            } else if let Some(worst) = a.boxes.iter_mut().max_by(|x, y| off(x).abs().total_cmp(&off(y).abs())).filter(|w| off(w).abs() > off(&b).abs()) {
                *worst = b;
            }
        }
        a.boxes[..a.n].sort_unstable_by(|x, y| (y.0.y + y.1.y).total_cmp(&(x.0.y + x.1.y)));
        a.w = 0;
        if !is_wing(self.class) {
            for w in others.filter(|w| w.reaches(p)).take(WAKES) {
                a.wakes[a.w] = w;
                a.w += 1;
            }
        }
    }

    /// One step of what the air does to the rotors, at `force` N of thrust in
    /// clean air. Turns and pushes the quad; returns what the thrust is
    /// multiplied by and how much a fall is damped (1/s).
    pub fn rotor_air(&mut self, dt: f32, force: f32, high: bool, terr: &Terrain, spec: &DroneSpec) -> (f32, f32) {
        let vis = spec.vis_scale;
        let (r, arm) = (PROP_R * vis, QUAD_ARM * vis);
        let up = self.up();
        let vi = induced(spec.mass * G, vis);
        let v_up = self.vel.dot(up);
        let along = (self.vel - up * v_up).length() / vi;
        let sink = -v_up / vi;
        // hubs as in prop_centers: right rear, right front, left front, left rear
        let uneven = |f: &[f32; 4]| Vec3::new(f[1] + f[2] - f[0] - f[3], 0.0, f[0] + f[1] - f[2] - f[3]);
        let mut each = [1.0f32; 4];
        let mut edge = Vec3::ZERO;
        let mut damp = 0.0;
        let mut landed = false;

        let low = !high || self.air.n > 0 || self.air.water.is_some();
        if low || self.air.w > 0 {
            let hubs = self.prop_centers(vis);
            if low && up.y > 0.0 {
                // sideways flight leaves the images behind
                let keep = up.y / (1.0 + self.vel.with_y(0.0).length_squared() / (vi * vi));
                let mut im = [[0.0f32; 4]; 4];
                let mut lowest = f32::MAX;
                for (k, hub) in hubs.iter().enumerate() {
                    self.air.below(terr, *hub, r, |z, w| {
                        // a block beside it is a wall
                        if z < 0.0 {
                            return;
                        }
                        lowest = lowest.min(z);
                        im[k].iter_mut().zip(images(z, r, arm)).for_each(|(a, b)| *a += b * w);
                        let agl = (z - 0.031 * vis - 0.06).max(0.0);
                        damp += CUSHION * 0.25 * w * (1.0 - (agl / CUSHION_H).min(1.0)).powi(2);
                    });
                }
                // the frame stands on it and can't tilt
                landed = lowest < 0.1 * vis;
                let body = im.iter().map(|i| i[3]).sum::<f32>() * 0.25;
                for (k, e) in each.iter_mut().enumerate() {
                    let x = im[k][0] + im[(k + 1) % 4][1] + im[(k + 3) % 4][1] + im[(k + 2) % 4][2] + body;
                    let c = self.air.above(hubs[k], r) * up.y;
                    *e = 1.0 / (1.0 - (x * keep).min(0.3) - c.min(0.25));
                }
                edge = uneven(&each) * (EDGE - 1.0);
            }
            if self.air.w > 0 {
                let mut wind = Vec3::ZERO;
                for (e, hub) in each.iter_mut().zip(hubs) {
                    let u = self.air.wakes[..self.air.w].iter().fold(Vec3::ZERO, |u, w| u + w.wind(hub));
                    *e -= (-u.dot(up) / (PITCH_SPEED * vi)).clamp(-0.5 * WAKE_MOST, WAKE_MOST);
                    wind += u * 0.25;
                }
                let speed = wind.length();
                self.vel += wind * (spec.drag * speed * dt);
                self.air.dirty = self.air.dirty.max(0.7 * smooth(0.1, 0.6, speed / vi));
            }
        }

        // The vortex ring needs a moment to form and is left behind sideways.
        // The air stays dirty for a while: the shaking comes with the thrust.
        let loaded = (2.0 * force / (spec.mass * G)).min(1.0);
        let ring = smooth(0.4, 0.9, sink) * (1.0 - smooth(1.3, 1.9, sink)) * (1.0 - smooth(0.35, 1.0, along)) * loaded;
        let dirty = smooth(0.3, 0.9, sink) * (1.0 - 0.6 * smooth(0.8, 2.5, along));
        let a = &mut self.air;
        let ease = |x: &mut f32, to: f32, up: f32, down: f32| {
            if to > 0.0 || *x > 1e-4 {
                *x += (to - *x) * (1.0 - (-dt / if to > *x { up } else { down }).exp());
            } else {
                *x = 0.0;
            }
        };
        ease(&mut a.ring, ring, 0.5, 0.15);
        ease(&mut a.dirty, dirty, 0.10, 0.25);
        if a.dirty > 0.005 {
            a.clock += dt;
            // 5 to 9 Hz and never in step; no dice, so that flights repeat
            for (k, e) in each.iter_mut().enumerate() {
                let k = k as f32;
                let s = 0.65 * (a.clock * (33.0 + 3.7 * k) + 1.9 * k).sin() + 0.35 * (a.clock * (55.0 - 4.3 * k) + 2.7 * k).sin();
                *e += SHAKE * a.dirty * s;
            }
        }

        // uneven thrust turns the quad until the flight controller answers
        let k = 0.25 * force / (spec.mass * (GYRATION * vis).powi(2)) * arm * std::f32::consts::FRAC_1_SQRT_2;
        let turn = (uneven(&each) + edge) * k;
        let fc = (1.3 * spec.motor_spool).clamp(0.02, 0.08);
        let to = if landed { Vec3::ZERO } else { (turn * fc).clamp_length_max(1.5) };
        if to != Vec3::ZERO || a.tilt.length_squared() > 1e-8 {
            a.tilt += (to - a.tilt) * (1.0 - (-dt / fc).exp());
            if self.crash_t <= 0.0 {
                self.rot = (self.rot * Quat::from_scaled_axis(a.tilt * dt)).normalize();
            }
        }

        let gain = 1.0 + ALONG * smooth(0.2, 0.9, along) * (1.0 - smooth(0.0, 0.8, -sink)) * (1.0 - smooth(0.4, 1.2, sink));
        (each.iter().sum::<f32>() * 0.25 * gain * (1.0 - RING_LOSS * a.ring), damp)
    }

    /// Height of a plane's wing over whatever is below it.
    pub fn wing_height(&self, terr: &Terrain) -> f32 {
        let mut z = f32::MAX;
        self.air.below(terr, self.pos, 0.05, |h, w| if w >= 0.5 { z = z.min(h) });
        z
    }
}

/// Speed of the air `h` below the rotors: the same jet as in `Wake`.
pub fn wash_speed(force: f32, vis: f32, h: f32) -> f32 {
    (2.0 * induced(force, vis)).min(6.8 * (force / RHO).sqrt() / h)
}

/// Below this height over the highest ground a quad has to look what is under
/// its propellers.
pub fn ge_height(vis: f32) -> f32 {
    (CUSHION_H + 0.06).max(GE_REACH * PROP_R * vis)
}

/// A wing `h` above the ground, in spans: what is left of its induced drag
/// (McCormick, Aerodynamics, Aeronautics and Flight Mechanics).
pub fn wing_near_ground(h: f32) -> f32 {
    if h >= 1.0 {
        return 1.0;
    }
    let x = (16.0 * h.max(0.03)).powi(2);
    let left = x / (1.0 + x);
    left + (1.0 - left) * h.max(0.0).powi(4)
}

#[cfg(test)]
mod tests {
    use super::*;


    fn flat() -> Terrain {
        voxel::leave();
        set_active_map_bounds(-1000.0, -1430.0, 2000.0, 2000.0);
        Terrain { h: vec![0.0; 161 * 161] }
    }

    /// A quad in hover trim whose propellers are at `y`.
    fn quad(class: usize, y: f32) -> Drone {
        let mut d = Drone::new();
        (d.class, d.on_pad) = (class, false);
        d.pos = Vec3::new(300.0, y - 0.031 * DRONE_SPECS[class].vis_scale, 300.0);
        d.rpm = RPM_FULL * hover(class);
        d
    }
    /// share of full speed that carries the weight at 6 x 4.2 V
    fn hover(class: usize) -> f32 {
        (DRONE_SPECS[class].mass * G / DRONE_SPECS[class].max_thrust).sqrt() * DRONE_SPECS[class].rated_v / 25.2
    }
    /// Fly for `secs` at `k` times the hover thrust.
    fn carried(d: &mut Drone, terr: &Terrain, hz: f32, secs: f32, k: f32, mut each: impl FnMut(&mut Drone)) {
        // the throttle for it: rpm is monotonous in it
        let want = RPM_FULL * k.sqrt() * hover(d.class);
        let (mut lo, mut hi) = (0.0f32, 1.0f32);
        for _ in 0..20 {
            let m = (lo + hi) / 2.0;
            if power::rpm_target(m, 1.0) > want { hi = m } else { lo = m }
        }
        for _ in 0..(secs * hz).round() as usize {
            each(d);
            (d.soc, d.batt_mah, d.pack_v, d.rpm) = (1.0, 1e9, 25.2, want);
            d.update(1.0 / hz, 0.0, 0.0, 0.0, lo, 0.0, [1.0; 3], &mut [], terr, true, DRONE_SPECS[d.class]);
        }
    }
    fn radius(class: usize) -> f32 {
        PROP_R * DRONE_SPECS[class].vis_scale
    }
    fn lift(d: &Drone, terr: &Terrain) -> f32 {
        let spec = DRONE_SPECS[d.class];
        d.clone_air().rotor_air(1e-4, spec.mass * G, false, terr, &spec).0
    }

    impl Drone {
        fn clone_air(&self) -> Drone {
            let mut d = Drone::new();
            (d.class, d.on_pad, d.pos, d.vel, d.rot, d.rpm, d.air) = (self.class, false, self.pos, self.vel, self.rot, self.rpm, self.air.clone());
            d
        }
        fn air_step(&mut self, dt: f32, thrust: f32, terr: &Terrain) -> f32 {
            let spec = DRONE_SPECS[self.class];
            self.rotor_air(dt, thrust * spec.mass * G, false, terr, &spec).0
        }
    }

    /// `cargo test --release aero_table -- --ignored --nocapture`
    #[test]
    #[ignore = "table"]
    fn aero_table() {
        let t = flat();
        for c in QUADS {
            let r = radius(c);
            let at = |k: f32| 100.0 * (lift(&quad(c, k * r), &t) - 1.0);
            println!("GE {c} R {r:.3} m vi {:.1} m/s: gain % at z/R {}", induced(DRONE_SPECS[c].mass * G, DRONE_SPECS[c].vis_scale), [1.0, 1.43, 2.0, 3.0, 4.0, 6.0, 8.0, 10.0].map(|k| format!("{k}: {:.1}", at(k))).join(", "));
        }
        for along in [0.0, 0.5, 1.0] {
            let c = 5;
            let vi = induced(DRONE_SPECS[c].mass * G, DRONE_SPECS[c].vis_scale);
            let loss = [0.0f32, 0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0].map(|s| {
                let mut d = quad(c, 200.0);
                d.vel = Vec3::new(along * vi, -s * vi, 0.0);
                let (mut sum, mut low, mut high) = (0.0, f32::MAX, 0.0f32);
                for i in 0..4000 {
                    let l = d.air_step(1.0 / 500.0, 1.0, &t);
                    d.rot = Quat::IDENTITY;
                    if i >= 2000 {
                        (sum, low, high) = (sum + l / 2000.0, low.min(l), high.max(l));
                    }
                }
                format!("{s}: {:.1} ({:.0}..{:.0})", 100.0 * (sum - 1.0), 100.0 * (low - 1.0), 100.0 * (high - 1.0))
            });
            println!("SINK class 5, along {along} vi, thrust % at sink/vi {}", loss.join(", "));
        }
        for c in [0, 5, 6, 8] {
            let up = 3.0;
            let w = Wake::of(5, Vec3::new(300.0, 50.0 + up, 300.0), Quat::IDENTITY, Vec3::ZERO, hover(5)).unwrap();
            println!("WAKE of class 5, {}", [1.0, 2.0, 3.0, 5.0, 8.0, 12.0].map(|z| {
                let mut d = quad(c, 53.0 - z);
                d.feel(0.0, std::iter::empty(), &[], [w].into_iter());
                format!("{z} m below: {:.1} m/s, class {c} {:.0} %", w.wind(Vec3::new(300.0, 53.0 - z, 300.0)).length(), 100.0 * (lift(&d, &t) - 1.0))
            }).join(", "));
        }
    }

    #[test]
    fn ground_effect_follows_the_published_model() {
        let t = flat();
        for c in QUADS {
            let (r, arm) = (radius(c), QUAD_ARM * DRONE_SPECS[c].vis_scale);
            for k in [1.0f32, 1.5, 2.0, 3.0, 5.0] {
                // Sanchez-Cuevas et al. 2017, equation 4
                let (z, d2, b2) = (k * r, 2.0 * arm * arm, 4.0 * arm * arm);
                let p = |x: f32| z / (x + 4.0 * z * z).powf(1.5);
                let says = 1.0 / (1.0 - (r / (4.0 * z)).powi(2) - r * r * p(d2) - 0.5 * r * r * p(2.0 * d2) - 2.0 * r * r * p(b2) * 2.0);
                let l = lift(&quad(c, z), &t);
                assert!((l - says).abs() < 0.002, "class {c} at {k} R: {l}, published {says}");
            }
            // nothing left higher up, and it never jumps on the way
            assert_eq!(lift(&quad(c, 10.0 * r), &t), 1.0);
            let mut last = lift(&quad(c, r), &t);
            for i in 1..400 {
                let l = lift(&quad(c, r + i as f32 * 0.025 * r), &t);
                assert!(l <= last && last - l < 0.02, "class {c}: {last} to {l}");
                last = l;
            }
            // flying along leaves it behind
            let mut d = quad(c, 1.5 * r);
            d.vel.x = 20.0;
            assert!(lift(&d, &t) - 1.0 < 0.3 * (lift(&quad(c, 1.5 * r), &t) - 1.0) + ALONG);
        }
    }

    #[test]
    fn roofs_water_and_blocks_are_ground_too() {
        let t = flat();
        let c = 5;
        let z = 1.5 * radius(c);
        let over = lift(&quad(c, z), &t);
        let roof = (Vec3::new(300.0, 10.0, 300.0), Vec3::new(5.0, 10.0, 5.0));
        let mut d = quad(c, 20.0 + z);
        assert_eq!(lift(&d, &t), 1.0, "nothing known about it yet");
        // a second box buried in the first adds nothing
        d.feel(0.0, [(roof.0 - Vec3::Y, roof.1), roof].into_iter(), &[], std::iter::empty());
        assert!((lift(&d, &t) - over).abs() < 1e-4);
        // across the seam of two boxes it stays the same
        for i in 0..20 {
            d.pos.x = 299.8 + 0.02 * i as f32;
            let half = |x: f32| (Vec3::new(x, 10.0, 300.0), Vec3::new(2.5, 10.0, 5.0));
            d.feel(0.0, [half(297.5), half(302.5)].into_iter(), &[], std::iter::empty());
            assert!((lift(&d, &t) - over).abs() < 1e-3);
        }
        let mut d = quad(c, 3.0 + z);
        d.feel(0.0, std::iter::empty(), &[WaterRect { x: 300.0, z: 300.0, hx: 20.0, hz: 20.0, top: 3.0 }], std::iter::empty());
        assert!((lift(&d, &t) - over).abs() < 1e-4);
        // under a roof it is drawn up
        let mut d = quad(c, 20.0);
        d.feel(0.0, [(Vec3::new(300.0, 21.0 + 1.0 * radius(c), 300.0), Vec3::new(5.0, 1.0, 5.0))].into_iter(), &[], std::iter::empty());
        let up = lift(&d, &t);
        assert!((1.05..1.15).contains(&up), "{up}");
        let (mut gates, _lock) = ([], TEST_GLOBALS.lock().unwrap_or_else(|e| e.into_inner()));
        let (b, pad, _) = voxel::enter(&mut gates);
        let mut d = quad(c, z);
        d.pos = Vec3::new(pad.x, d.pos.y + b.height(pad.x, pad.z), pad.z);
        let on_blocks = lift(&d, &b);
        voxel::leave();
        assert!((on_blocks - over).abs() < 1e-3, "{on_blocks} {over}");
    }

    /// Under a bridge or an arch the ground below counts, not the rock above.
    #[test]
    fn under_an_arch_there_is_ground_too() {
        let _lock = TEST_GLOBALS.lock().unwrap_or_else(|e| e.into_inner());
        let (flat_t, c) = (flat(), 5);
        let z = 1.5 * radius(c);
        let over = lift(&quad(c, z), &flat_t);
        for w in [places::LANDWASSER, places::ETRETAT] {
            let (_, t, ..) = places::enter(w);
            let (mut under, mut best) = (0, 0.0f32);
            for i in 0..250_000 {
                let (x, z0) = ((i % 500) as f32 * 2.0 - 500.0, (i / 500) as f32 * 2.0 - 500.0);
                let top = t.height(x, z0);
                let gap = |k: i32| places::below(Vec3::new(x, top - 8.0 * k as f32, z0)).filter(|y| *y < top - 8.0);
                let Some(low) = (1..6).find_map(gap) else { continue };
                let mut d = quad(c, z);
                d.pos = Vec3::new(x, low + z, z0);
                (under, best) = (under + 1, best.max(lift(&d, &t)));
            }
            places::leave();
            assert!(under > 5, "{w}: {under} places");
            assert!(best > 1.0 + 0.8 * (over - 1.0), "{w}: {best} {over}");
        }
    }

    /// Half over the edge of a roof it is pushed off the roof, not onto it,
    /// by as much at every frame rate.
    #[test]
    fn an_edge_tilts_the_quad() {
        let t = flat();
        for c in [0, 5, 8] {
            let run = |hz: f32, acro: bool| {
                let mut d = quad(c, 20.0 + 1.6 * radius(c));
                d.acro = acro;
                let y = d.pos.y;
                carried(&mut d, &t, hz, 0.5, 1.0, |d| {
                    // only the turning counts here
                    (d.pos, d.vel) = (Vec3::new(300.0, y, 300.0), Vec3::ZERO);
                    d.feel(1.0 / hz, [(Vec3::new(297.0, 10.0, 300.0), Vec3::new(3.0, 10.0, 5.0))].into_iter(), &[], std::iter::empty());
                });
                d.euler().1.to_degrees()
            };
            let fine = run(480.0, true);
            assert!((1.0..12.0).contains(&fine), "class {c}: {fine} deg to the right in half a second");
            assert!(run(480.0, false).abs() < 2.0, "class {c}: angle mode holds it");
            for hz in [30.0, 60.0, 240.0] {
                assert!((run(hz, true) - fine).abs() < 0.05 * fine, "class {c} at {hz}: {} of {fine}", run(hz, true));
            }
        }
    }

    #[test]
    fn sinking_into_the_own_wash_costs_thrust_until_it_flies_out() {
        let t = flat();
        for c in QUADS {
            let vi = induced(DRONE_SPECS[c].mass * G, DRONE_SPECS[c].vis_scale);
            // how far the ring is formed after two seconds
            let ring = |sink: f32, along: f32, thrust: f32| {
                let mut d = quad(c, 200.0);
                d.vel = Vec3::new(along * vi, -sink * vi, 0.0);
                for _ in 0..1000 {
                    d.air_step(0.002, thrust, &t);
                    d.rot = Quat::IDENTITY;
                }
                d.air.ring
            };
            assert_eq!(ring(0.0, 0.0, 1.0), 0.0);
            assert_eq!(ring(-2.0, 0.0, 1.0), 0.0, "climbing");
            assert!(ring(1.0, 0.0, 1.0) > 0.95 && ring(1.0, 1.0, 1.0) < 0.01, "class {c}: sideways out of it");
            assert!(ring(2.2, 0.0, 1.0) < 0.01, "faster than its wash");
            assert!(ring(1.0, 0.0, 0.0) < 0.01, "no thrust, no wash");
        }
    }

    /// A long drop, then full throttle: the quad shakes, a little, and more
    /// than when the same punch comes out of a hover. (The biggest hardly do:
    /// their packs carry no more than what the motors are made for.)
    #[test]
    fn catching_a_drop_shakes_the_quad() {
        let t = flat();
        for c in QUADS {
            let run = |hz: f32, sink: f32| {
                let mut d = quad(c, 150.0);
                d.vel.y = -sink;
                let (mut turned, mut most, mut last) = (0.0f32, 0.0f32, d.rot);
                for i in 0..(1.2 * hz) as usize {
                    let thr = if (i as f32) < 0.5 * hz { 0.1 } else { 1.0 };
                    (d.soc, d.batt_mah) = (1.0, 1e9);
                    d.update(1.0 / hz, 0.0, 0.0, 0.0, thr, 0.0, [1.0; 3], &mut [], &t, true, DRONE_SPECS[c]);
                    turned += last.angle_between(d.rot).to_degrees();
                    most = most.max(d.up().angle_between(Vec3::Y).to_degrees());
                    last = d.rot;
                }
                (turned, most)
            };
            let (turned, most) = run(240.0, 10.0);
            println!("class {c}: shakes through {turned:.1} deg, at most {most:.1} off level");
            let least = if matches!(c, 8 | 19) { 0.2 } else { 0.8 };
            assert!((least..40.0).contains(&turned) && most < 5.0, "class {c}: {turned} deg in all, {most} at most");
            for hz in [30.0, 60.0] {
                assert!((run(hz, 10.0).1 - most).abs() < 0.35, "class {c} at {hz}: {} of {most}", run(hz, 10.0).1);
            }
        }
    }

    #[test]
    fn the_wash_of_others_pushes_and_can_be_flown_through() {
        let t = flat();
        for (upper, c) in [(5, 5), (8, 0), (0, 8), (8, 8), (6, 5)] {
            let hz = 120.0;
            let other = Wake::of(upper, Vec3::new(300.0, 53.0, 300.0), Quat::IDENTITY, Vec3::ZERO, hover(upper)).unwrap();
            let run = |thr_more: f32, at: f32| {
                let mut d = quad(c, 50.0);
                (d.acro, d.pos.x) = (false, 300.0 + at);
                carried(&mut d, &t, hz, 1.0, 1.0 + thr_more, |d| d.feel(1.0 / hz, std::iter::empty(), &[], [other].into_iter()));
                assert_eq!(d.crashes, 0);
                d
            };
            let below = run(0.0, 0.0).vel.y;
            let beside = run(0.0, 4.0).vel.y;
            println!("{c} below {upper}: {below:.2} m/s after a second, {beside:.2} beside it");
            assert!(below < beside - 0.05 && below > beside - 5.0, "{c} below {upper}: {below}, {beside} beside it");
            assert!(run(1.0, 0.0).vel.y > 0.0, "twice the hover thrust climbs through");
        }
        assert!(Wake::of(FIRST_WING, Vec3::ZERO, Quat::IDENTITY, Vec3::ZERO, 1.0).is_none());
        // a fast one leaves it behind instead of below
        let fast = Wake::of(5, Vec3::ZERO, Quat::IDENTITY, Vec3::X * 20.0, hover(5)).unwrap();
        assert!(fast.wind(Vec3::Y * -4.0).length() < 0.1 && fast.wind(Vec3::new(-4.0, -1.6, 0.0)).length() > 0.5);
    }

    #[test]
    fn a_wing_floats_near_the_ground() {
        assert_eq!(wing_near_ground(1.0), 1.0);
        assert!(wing_near_ground(0.5) > 0.98 && (0.68..0.76).contains(&wing_near_ground(0.1)));
        let mut last = 0.0;
        for i in 0..=100 {
            let k = wing_near_ground(i as f32 * 0.01);
            assert!(k >= last && k > 0.1);
            last = k;
        }
    }
}
