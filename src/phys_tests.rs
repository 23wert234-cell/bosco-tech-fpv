//! Physics measured the way the game runs it: one call per frame, then the
//! collisions with everything around. `cargo test --release phys_ -- --ignored
//! --nocapture --test-threads=1` prints the speed, trace and flight tables.
use super::*;

pub(crate) struct World {
    /// like the game's: "FrostDam/HighWire"
    pub(crate) key: String,
    pub(crate) gates: Vec<Gate>,
    pub(crate) terr: Terrain,
    pub(crate) lm: Vec<Landmark>,
    pub(crate) structs: Vec<Prop>,
    pub(crate) obs: Vec<Obstacle>,
    pub(crate) water: Vec<WaterRect>,
    kind: WorldKind,
}

pub(crate) fn load(name: &str, course: Option<&str>) -> World {
    let key = format!("{name}/{}", course.unwrap_or("FREESTYLE"));
    let mut pal = palette_for(name);
    pal.open = course.is_none();
    pal.seed = course_seed(name, course.unwrap_or("FREESTYLE"));
    let mut gates = match course {
        None => Vec::new(),
        Some(c) => build_gates_for_course(name, c, pal.seed, &pal.course),
    };
    if name == voxel::WORLD {
        let (terr, pad, yaw) = voxel::enter(&mut gates);
        set_active_pad(pad, yaw);
        let lm = vec![voxel::sea()];
        return World { key, gates, terr, water: water_rects(&lm), lm, structs: Vec::new(), obs: Vec::new(), kind: pal.kind };
    }
    voxel::leave();
    if places::is(name) {
        let (_, terr, lm, pad, yaw) = places::enter(name);
        set_active_pad(pad, yaw);
        return World { key, gates, terr, water: water_rects(&lm), lm, structs: Vec::new(), obs: places::obstacles().unwrap_or_default(), kind: pal.kind };
    }
    places::leave();
    let tex = Texture2D::from_miniquad_texture(miniquad::TextureId::from_raw_id(miniquad::RawId::OpenGl(0)));
    let (mut g, _, mut terr) = build_terrain(&tex, &tex, &pal);
    placement::settle_gates(&mut gates, &terr);
    let (pad, yaw) = pad_for_world(&gates, &terr);
    set_active_pad(pad, yaw);
    let mut lm = build_world_landmarks(&pal, &terr, &gates, pad);
    let structs = if pal.open { build_freestyle(pal.seed, &pal, &terr) } else { Vec::new() };
    nature::carve_lake(&mut terr, &mut g, &mut lm, &structs, &pal, &gates, pad);
    let obs = build_world_obstacles(pal.seed, &pal, &terr, &lm, &structs, &gates, pad);
    World { key, gates, water: water_rects(&lm), terr, lm, structs, obs, kind: pal.kind }
}

fn courses() -> Vec<(String, String)> {
    let ws: Vec<WorldEntry> = serde_json::from_str(WORLDS_JSON).unwrap();
    ws.iter()
        .map(|w| (w.world.clone(), course_list(w).into_iter().find(|c| c != "FREESTYLE").unwrap_or("Block_Run".into())))
        .collect()
}

pub(crate) struct Sim {
    pub(crate) d: Drone,
    pub(crate) time: f32,
    was_wet: bool,
    pub(crate) block_from: Vec3,
    /// where it was a frame before it was put somewhere else, and in water
    pub(crate) left: Option<(Vec3, bool)>,
    near: near::Near,
    spent: std::time::Duration,
}

impl Sim {
    pub(crate) fn new(class: usize, w: &World) -> Sim {
        let mut d = Drone::new();
        d.class = class;
        place_on_pad(&mut d, &w.terr);
        Sim { block_from: d.pos, d, time: 0.0, was_wet: false, left: None, near: Default::default(), spent: Default::default() }
    }

    /// The countdown.
    pub(crate) fn wait(&mut self, w: &mut World) {
        for _ in 0..10 {
            self.frame(w, 1.0 / 60.0, [0.0; 4], 1.0, [1.0; 3]);
        }
        self.d.on_pad = false;
    }

    /// The physics part of the main loop.
    pub(crate) fn frame(&mut self, w: &mut World, dt: f32, [p, r, y, t]: [f32; 4], wind: f32, rate: [f32; 3]) {
        let d = &mut self.d;
        let spec = effective_drone_spec(DRONE_SPECS[d.class], wing::build_for(d.class, DroneBuild::default()));
        let begin = std::time::Instant::now();
        let agl = d.pos.y - w.terr.floor(d.pos);
        d.gust = gust_accel(self.time, wind, gust_exposure(w.kind), agl);
        d.batt_mah = spec.batt_mah;
        if is_wing(d.class) {
            wing::prepare(d, &wing::Scene { gates: &w.gates, terr: &w.terr, landmarks: &w.lm, structs: &w.structs, obstacles: &w.obs });
        }
        d.feel(dt, self.near.boxes.iter().copied(), &w.water, std::iter::empty());
        let was = (d.pos, d.drowned);
        d.update(dt, p, r, y, t, wind, rate, &mut w.gates, &w.terr, true, spec);
        if d.ev_respawn {
            self.left = Some(was);
        }
        d.racing |= d.next > 0;
        let wet = if self.was_wet {
            water_surface(&w.water, d.pos).is_some_and(|top| d.pos.y < top)
        } else {
            nature::in_water(&w.water, d.pos)
        };
        if wet {
            d.drown();
            d.vel = water_drag(d.vel, dt);
        }
        self.was_wet = wet;
        let vis = DRONE_SPECS[d.class].vis_scale;
        self.near.update(d.pos, 0, &w.obs, &w.structs, &w.lm);
        self.near.seat(d);
        for &i in &self.near.obstacles {
            let o = &mut w.obs[i];
            let pre = d.vel;
            if o.collide_drone(d, vis) {
                let dv = d.vel - pre;
                if dv.length() > CRASH_GROUND_V && d.crash_t <= 0.0 {
                    d.crash(dv.length(), dv.normalize_or_zero());
                }
            }
        }
        if solid::active() {
            let from = if self.block_from.distance(d.pos) < 6.0 { self.block_from } else { d.pos };
            d.collide_blocks(from, vis);
            self.block_from = d.pos;
        }
        for &(c, h) in &self.near.boxes {
            d.collide_aabb_drone(c, h, vis);
        }
        d.ev_respawn = false;
        self.spent += begin.elapsed();
        self.time += dt;
    }
}

/// The game's demo pilot for the quads.
pub(crate) fn demo(d: &mut Drone, key: &str, gates: &[Gate], terr: &Terrain, last_pitch: f32) -> [f32; 4] {
    d.acro = false;
    d.mot.airmode = true;
    if is_wing(d.class) {
        return wing::demo(d, gates, terr);
    }
    let hint = demo_hint(key, d.next);
    let gy = gates.get(d.next).map_or(3.0, |g| g.c.y + g.height() * 0.5 + hint.lift(d, g));
    let thr = (HOVER_TRM + (gy - d.pos.y) * 0.25 - d.vel.y * 0.12 + last_pitch.abs() * 0.25).clamp(0.3, 1.0);
    let thr = power::autopilot_stick(d, thr);
    let Some(g) = gates.get(d.next) else { return [0.0, 0.0, 0.0, thr] };
    let to = g.demo_aim(d.pos) - d.pos;
    let dist = to.x.hypot(to.z).max(0.5);
    let yaw = d.yaw();
    let err = ((-to.x).atan2(-to.z) - yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    let (f, r) = (Vec3::new(-yaw.sin(), 0.0, -yaw.cos()), Vec3::new(yaw.cos(), 0.0, -yaw.sin()));
    let want = (to.dot(r) * 0.8).clamp(-8.0, 8.0) + demo_dodge(d, gates, terr).dot(r);
    [
        ((d.vel.dot(f) - (dist * 0.8).clamp(2.0, hint.fast)) * 0.06).clamp(-0.9, 0.5),
        ((want - d.vel.dot(r)) * 0.06).clamp(-0.8, 0.8),
        (err * 2.0).clamp(-1.0, 1.0),
        thr,
    ]
}

/// So much may one aircraft ask of a map in a frame (`places::work`).
const MOST_WORK: u64 = 150_000;

/// The demo pilot flies through all gates: seconds from the start, how often
/// it hit something and the gate it got to.
fn lap(w: &mut World) -> (f32, usize, usize) {
    lap_of(0, w, false)
}

thread_local!(static LEFT: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) });

/// `swap`: with a fresh pack when the first one is nearly empty.
fn lap_of(class: usize, w: &mut World, swap: bool) -> (f32, usize, usize) {
    let mut s = Sim::new(class, w);
    s.wait(w);
    let (mut pitch, mut hits, mut stuck, mut work) = (0.0, Vec::new(), (0, 0.0), 0);
    while s.d.next < w.gates.len() && !s.d.finished && s.time < 400.0 && s.time - stuck.1 < 30.0 {
        let st = demo(&mut s.d, &w.key, &w.gates, &w.terr, pitch);
        pitch = st[0];
        if swap && s.d.soc < 0.12 {
            s.d.soc = 1.0;
        }
        let was = s.d.crash_t;
        places::work::take();
        s.frame(w, 1.0 / 60.0, st, 0.0, [1.0; 3]);
        work = work.max(places::work::take());
        if was <= 0.0 && s.d.crash_t > 0.0 {
            hits.push((s.d.next, s.d.pos.round()));
        }
        if s.d.next != stuck.0 {
            stuck = (s.d.next, s.time);
        }
    }
    if !hits.is_empty() || s.d.next < w.gates.len() && !s.d.finished {
        println!("  before gate, at: {hits:?}, stopped before {} at {:.0}", s.d.next, s.d.pos);
    }
    LEFT.set(s.d.soc);
    println!("  work of a frame at most {work}");
    assert!(work < MOST_WORK || is_wing(class), "{}: {work}", w.key);
    (s.time, hits.len(), s.d.next)
}

struct Rnd(u32);
impl Rnd {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }
    fn pm(&mut self) -> f32 {
        self.next() * 2.0 - 1.0
    }
}

fn mix(h: &mut u64, d: &Drone) {
    let w = d.wing.w;
    for v in [d.pos.x, d.pos.y, d.pos.z, d.vel.x, d.vel.y, d.vel.z, d.rot.x, d.rot.y, d.rot.z, d.rot.w, d.rpm, d.soc, d.pack_v, w.x, w.y, w.z, d.crash_t, d.race_t, d.ev_pan, d.wing.vario] {
        *h = (*h ^ v.to_bits() as u64).wrapping_mul(0x100_0000_01b3);
    }
    *h = (*h ^ (d.crashes as u64 * 64 + d.next as u64 * 4 + d.damaged as u64 * 2 + d.ev_bump as u64)).wrapping_mul(0x100_0000_01b3);
}

/// One line per world and class: fingerprint of every state on the way, and
/// the time a simulated second takes. Two flights each: the demo pilot, and
/// random acro sticks that are thrown at trees, walls and gates.
#[test]
#[ignore = "benchmark"]
fn phys_bench() {
    let only = std::env::var("PH_WORLD").ok();
    let reps: usize = std::env::var("PH_REPS").ok().and_then(|s| s.parse().ok()).unwrap_or(1);
    for (name, course) in courses() {
        if only.as_ref().is_some_and(|o| !o.split(',').any(|x| x == name)) {
            continue;
        }
        for free in [false, true] {
            let mut w = load(&name, (!free).then_some(course.as_str()));
            for class in [0, 5, 8, 9, 12] {
                let (mut hash, mut best, mut end, mut hits) = (0u64, f64::MAX, (0, 0), 0);
                for _ in 0..reps {
                    hash = 0xcbf2_9ce4_8422_2325;
                    hits = 0;
                    w.obs.iter_mut().for_each(|o| o.restore());
                    let mut s = Sim::new(class, &w);
                    s.wait(&mut w);
                    s.spent = Default::default();
                    let mut rnd = Rnd(77 + class as u32);
                    let (mut st, secs) = ([0.0f32; 4], 60);
                    let mut frame = 0;
                    for sec in 0..secs {
                        for _ in 0..60 {
                            if !free {
                                st = demo(&mut s.d, &w.key, &w.gates, &w.terr, st[0]);
                            } else {
                                if frame % 20 == 0 {
                                    st = [rnd.pm() * 0.4, rnd.pm() * 0.4, rnd.pm(), 0.3 + 0.5 * rnd.next()];
                                    s.d.acro = sec % 3 != 0;
                                }
                                // next to something solid, on the way into it
                                if frame % 90 == 0 {
                                    let k = rnd.next();
                                    let at = if k < 0.4 && !w.obs.is_empty() {
                                        w.obs[(rnd.next() * w.obs.len() as f32) as usize].p + Vec3::Y * 2.0 * rnd.next()
                                    } else if k < 0.6 && !w.structs.is_empty() {
                                        w.structs[(rnd.next() * w.structs.len() as f32) as usize].c
                                    } else {
                                        let l = &w.lm[(rnd.next() * w.lm.len() as f32) as usize];
                                        l.0 + Vec3::Y * l.1.y * 0.5 * rnd.pm()
                                    };
                                    let mut dir = Vec3::new(rnd.pm(), 0.4 * rnd.next(), rnd.pm()).normalize_or(Vec3::X);
                                    if name == voxel::WORLD {
                                        dir = Vec3::new(rnd.pm(), 0.1 * rnd.next(), rnd.pm()).normalize_or(Vec3::X);
                                    }
                                    let at = if name == voxel::WORLD {
                                        let q = active_pad().0 + Vec3::new(rnd.pm() * 250.0, 0.0, rnd.pm() * 250.0);
                                        Vec3::new(q.x, w.terr.height(q.x, q.z) + 3.0 * rnd.next(), q.z)
                                    } else {
                                        at
                                    };
                                    s.d.pos = at + dir * 9.0;
                                    s.d.pos.y = s.d.pos.y.max(w.terr.height(s.d.pos.x, s.d.pos.z) + 0.3);
                                    s.d.vel = -dir * (4.0 + 22.0 * rnd.next());
                                    s.d.crash_t = 0.0;
                                }
                            }
                            s.frame(&mut w, 1.0 / 60.0, st, 1.0, [1.0; 3]);
                            hits += (std::mem::take(&mut s.d.ev_bump) || std::mem::take(&mut s.d.ev_crash)) as u32;
                            mix(&mut hash, &s.d);
                            frame += 1;
                            s.d.soc = s.d.soc.max(0.5);
                        }
                    }
                    best = best.min(s.spent.as_secs_f64() / secs as f64 * 1e6);
                    end = (s.d.next, s.d.crashes);
                }
                println!("PH {name} {} c{class} {hash:016x} us/s {best:.1} gates {} crashes {} hits {hits} obs {} boxes {}", if free { "free" } else { "race" }, end.0, end.1, w.obs.len(), w.lm.len() + w.structs.len());
            }
        }
    }
    voxel::leave();
}

const RATES: [f32; 4] = [30.0, 60.0, 144.0, 240.0];

pub(crate) fn flat() -> Terrain {
    voxel::leave();
    set_active_map_bounds(-1000.0, -1430.0, 2000.0, 2000.0);
    Terrain { h: vec![0.0; 161 * 161] }
}

/// A quad in the air with its motors at a throttle.
fn quad(class: usize, y: f32, thr: f32) -> Drone {
    let mut d = Drone::new();
    d.class = class;
    d.on_pad = false;
    d.pos = Vec3::new(300.0, y, 300.0);
    d.rpm = power::rpm_target(thr, 1.0);
    d
}

fn fly(d: &mut Drone, terr: &Terrain, hz: f32, secs: f32, wind: f32, mut sticks: impl FnMut(f32, &mut Drone) -> [f32; 4]) {
    for i in 0..(secs * hz).round() as usize {
        d.soc = 1.0;
        d.batt_mah = 1e9;
        let [p, r, y, t] = sticks(i as f32 / hz, d);
        d.update(1.0 / hz, p, r, y, t, wind, [1.0; 3], &mut [], terr, true, DRONE_SPECS[d.class]);
    }
}

/// What a pilot knows a quad by: hover throttle, level top speed at 45 deg,
/// climb after 3 s of full throttle, time for a full roll, height lost
/// stopping a 12 m/s fall, distance to stop from 20 m/s, fall speed.
fn figures(class: usize, hz: f32) -> [f32; 7] {
    let t = flat();
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..14 {
        let m = (lo + hi) / 2.0;
        let mut d = quad(class, 100.0, m);
        fly(&mut d, &t, hz, 2.0, 0.0, |_, _| [0.0, 0.0, 0.0, m]);
        if d.vel.y > 0.0 { hi = m } else { lo = m }
    }
    let hover = (lo + hi) / 2.0;
    let mut d = quad(class, 100.0, 1.0);
    d.rot = orient(0.0, -45f32.to_radians(), 0.0);
    fly(&mut d, &t, hz, 12.0, 0.0, |_, d| { d.pos.y = 100.0; d.vel.y = 0.0; [0.0, 0.0, 0.0, 1.0] });
    let top = d.vel.x.hypot(d.vel.z);
    let mut d = quad(class, 60.0, hover);
    fly(&mut d, &t, hz, 3.0, 0.0, |_, d| { d.pos.y = d.pos.y.min(100.0); [0.0, 0.0, 0.0, 1.0] });
    let climb = d.vel.y;
    let mut d = quad(class, 100.0, hover);
    let (mut turned, mut last, mut roll) = (0.0f32, Vec3::X, 9.0f32);
    fly(&mut d, &t, hz, 1.0, 0.0, |s, d| {
        let x = d.rot * Vec3::X;
        let step = last.angle_between(x);
        if turned < std::f32::consts::TAU && turned + step >= std::f32::consts::TAU {
            roll = s - (turned + step - std::f32::consts::TAU) / step / hz;
        }
        turned += step;
        last = x;
        [0.0, 1.0, 0.0, hover]
    });
    let mut d = quad(class, 100.0, 0.0);
    d.vel.y = -12.0;
    let mut low = 100.0f32;
    fly(&mut d, &t, hz, 3.0, 0.0, |_, d| { low = low.min(d.pos.y); [0.0, 0.0, 0.0, 1.0] });
    let drop = 100.0 - low;
    // angle mode, nose up against 20 m/s
    let mut d = quad(class, 100.0, hover);
    d.acro = false;
    d.vel.z = -20.0;
    let mut far = 0.0f32;
    fly(&mut d, &t, hz, 6.0, 0.0, |_, d| { far = far.max(300.0 - d.pos.z); d.pos.y = 100.0; [0.7, 0.0, 0.0, hover] });
    let mut d = quad(class, 100.0, 0.0);
    fly(&mut d, &t, hz, 12.0, 0.0, |_, d| { d.pos.y = 100.0; [0.0; 4] });
    [hover, top, climb, roll, drop, far, -d.vel.y]
}

#[test]
#[ignore = "table"]
fn phys_figures() {
    println!("FIG class   hz    hover     top   climb  roll360    drop    stop    fall");
    for c in QUADS {
        for hz in RATES {
            println!("FIG {c:5} {hz:4} {}", figures(c, hz).map(|v| format!("{v:8.3}")).join(""));
        }
    }
}

/// Things that go wrong, counted.
#[test]
#[ignore = "table"]
fn phys_probe() {
    let t = flat();
    // how often a quad ends up behind a 0.3 m wall, a tree trunk, a gate post
    for hz in RATES {
        for v in [15.0f32, 30.0, 45.0] {
            let (mut wall, mut tree, mut post, mut n, mut quiet) = (0, 0, 0, 0, 0);
            for c in [0, 5, 8] {
                for k in 0..40 {
                    n += 1;
                    let vis = DRONE_SPECS[c].vis_scale;
                    let start = |z: f32| {
                        let mut d = quad(c, 50.0, 0.5);
                        d.pos.z = 300.0 + z + k as f32 * v / hz / 40.0;
                        d.vel.z = -v;
                        d
                    };
                    let behind = |d: &Drone| d.crash_t <= 0.0 && d.pos.z < 298.0;
                    let mut d = start(4.0);
                    fly(&mut d, &t, hz, 9.0 / v, 0.0, |_, d| { d.collide_aabb_drone(Vec3::new(300.0, 50.0, 300.0), Vec3::new(5.0, 9.0, 0.15), vis); [0.0, 0.0, 0.0, 0.5] });
                    wall += behind(&d) as i32;
                    quiet += (!behind(&d) && d.crashes == 0) as i32;
                    let mut o = Obstacle::new(Vec3::new(300.0, 49.0, 300.0), 2.6, Species::Pine);
                    o.hp = f32::INFINITY;
                    let mut d = start(4.0);
                    fly(&mut d, &t, hz, 9.0 / v, 0.0, |_, d| { o.collide_drone(d, vis); [0.0, 0.0, 0.0, 0.5] });
                    tree += behind(&d) as i32;
                    let mut g = [Gate { c: Vec3::new(302.2, 49.0, 300.0), yaw: std::f32::consts::PI, flash: 0.0, shape: 0 }];
                    let mut d = start(4.0);
                    for _ in 0..(9.0 / v * hz) as usize {
                        d.update(1.0 / hz, 0.0, 0.0, 0.0, 0.5, 0.0, [1.0; 3], &mut g, &t, true, DRONE_SPECS[c]);
                    }
                    post += behind(&d) as i32;
                }
            }
            println!("THROUGH {hz:4} fps {v:3} m/s: wall {wall}/{n} (stopped but not crashed {quiet}) trunk {tree}/{n} post {post}/{n}");
        }
    }
    // hands off in the wind
    for wind in [1.0, 5.0] {
        for c in [0, 5, 8] {
            let mut d = quad(c, 100.0, 0.5);
            d.acro = false;
            fly(&mut d, &t, 60.0, 60.0, wind, |_, d| { d.pos.y = 100.0; d.vel.y = 0.0; [0.0, 0.0, 0.0, 0.5] });
            println!("DRIFT class {c}: {:.1} m/s in {:.0} m/s of wind", d.vel.length(), WIND_MS * wind);
        }
    }
    // one arm against a wall end
    for hz in RATES {
        for c in [0, 5, 8] {
            let vis = DRONE_SPECS[c].vis_scale;
            let mut d = quad(c, 50.0, 0.5);
            d.vel.z = -3.0;
            d.pos.z = 300.6;
            fly(&mut d, &t, hz, 0.7, 0.0, |_, d| { d.collide_aabb_drone(Vec3::new(301.0 + 0.10 * vis, 50.0, 300.0), Vec3::new(1.0, 9.0, 0.15), vis); [0.0, 0.0, 0.0, 0.5] });
            println!("ARM {hz:4} fps class {c}: nose turned {:6.1} deg, vel {:.1}", d.fwd().angle_between(Vec3::NEG_Z).to_degrees(), d.vel);
        }
    }
    // at rest: on the ground, a slope and a roof
    let slope = Terrain { h: (0..161 * 161).map(|i| (i % 161) as f32 * 12.5 * 0.3).collect() };
    for hz in RATES {
        for (what, terr, roof) in [("ground", &t, false), ("slope", &slope, false), ("roof", &t, true)] {
            for thr in [0.0, 0.2] {
                for tilt in [0.0, 0.5] {
                    let mut d = quad(5, 0.0, 0.0);
                    d.pos.y = if roof { 21.0 } else { terr.height(300.0, 300.0) + 0.6 };
                    d.rot = orient(0.0, tilt, 0.3 * tilt);
                    let (mut a, mut path) = (Vec3::ZERO, 0.0);
                    fly(&mut d, terr, hz, 6.0, 0.0, |s, d| {
                        if roof { d.collide_aabb_drone(Vec3::new(300.0, 10.0, 300.0), Vec3::splat(10.0), 0.92) }
                        if s > 4.0 { path += a.distance(d.pos); }
                        a = d.pos;
                        [0.0, 0.0, 0.0, thr]
                    });
                    println!("REST {hz:4} fps {what:6} thr {thr} tilt {tilt}: {path:.3} m in 2 s, up {:.2}, crashes {}", d.up().y, d.crashes);
                }
            }
        }
    }
    // a wreck on the ground
    for hz in RATES {
        let mut d = quad(5, 1.0, 0.5);
        d.vel = Vec3::new(0.0, -8.0, -20.0);
        let (mut turned, mut last) = (0.0f32, d.rot);
        fly(&mut d, &t, hz, 1.4, 0.0, |_, d| { turned += last.angle_between(d.rot); last = d.rot; [0.0; 4] });
        println!("WRECK {hz:4} fps: slides {:.1} m, turns {:.0} deg", 300.0 - d.pos.z, turned.to_degrees());
    }
    // how the same sticks end up
    for c in [0, 5, 8] {
        let run = |hz: f32| {
            let mut d = quad(c, 100.0, 0.5);
            d.rpm = RPM_IDLE;
            fly(&mut d, &t, hz, 6.0, 1.0, |s, d| {
                d.acro = s < 3.0;
                let k = (s * 2.0 + 1e-3) as i32;
                [[-0.2, 0.0, 0.1][(k % 3) as usize], [0.3, -0.3][(k % 2) as usize], 0.2, if k % 4 == 0 { 0.8 } else { 0.55 }]
            });
            d.pos
        };
        let best = run(1920.0);
        println!("SAME class {c}: {:.0} m flown, off by {}", best.distance(Vec3::new(300.0, 100.0, 300.0)), RATES.map(|h| format!("{:.2} m at {h}", run(h).distance(best))).join(", "));
    }
}

// ---- what has to stay true ----

/// The figures at 240 fps before the physics were reworked: what medals and
/// muscle memory are built on. The hover stick and the climb are newer: from
/// when the motors got a measured curve and the packs a real sag (power.rs).
const KNOWN: [[f32; 7]; FIRST_WING] = [
    [0.287, 12.15, 30.18, 0.500, 1.67, 21.46, 15.33],
    [0.304, 13.17, 33.04, 0.500, 1.80, 22.26, 16.21],
    [0.274, 16.25, 41.47, 0.500, 1.54, 23.78, 18.07],
    [0.288, 17.08, 42.78, 0.500, 1.67, 24.46, 19.06],
    [0.259, 19.22, 48.52, 0.500, 1.50, 25.24, 20.16],
    [0.282, 20.40, 49.45, 0.500, 2.00, 26.68, 22.36],
    [0.376, 17.90, 37.12, 0.546, 4.31, 27.18, 23.45],
    [0.402, 20.29, 38.93, 0.547, 4.29, 28.32, 25.68],
    [0.454, 21.53, 34.74, 0.570, 6.71, 30.03, 28.71],
];

#[test]
fn quads_keep_their_figures_at_every_frame_rate() {
    for (c, known) in KNOWN.iter().enumerate() {
        for hz in RATES {
            let f = figures(c, hz);
            for k in 0..7 {
                // the own wash (aero.rs) makes stopping a fall and braking a
                // little longer, and the roll has to be got going (motors.rs)
                let most = match k { 3 => 0.16, 4 => 0.10, 5 => 0.05, 1 => 0.07, _ => 0.015 };
                assert!((f[k] / known[k] - 1.0).abs() < most, "class {c} at {hz} fps, figure {k}: {f:?}, known as {known:?}");
            }
        }
    }
}

/// Seconds a full battery lasts at a throttle, level at the speed that makes
/// at a lean.
fn lasts(class: usize, lean: f32, thr: f32) -> f32 {
    let t = flat();
    let mut d = quad(class, 100.0, thr);
    d.rot = orient(0.0, -lean, 0.0);
    fly(&mut d, &t, 120.0, 8.0, 0.0, |_, d| { (d.pos.y, d.vel.y) = (100.0, 0.0); [0.0, 0.0, 0.0, thr] });
    (d.soc, d.batt_mah) = (1.0, DRONE_SPECS[class].batt_mah);
    let secs = 10.0;
    for _ in 0..(secs * 120.0) as usize {
        (d.pos.y, d.vel.y) = (100.0, 0.0);
        d.update(1.0 / 120.0, 0.0, 0.0, 0.0, thr, 0.0, [1.0; 3], &mut [], &t, true, DRONE_SPECS[class]);
    }
    secs / (1.0 - d.soc)
}

/// The sizes that came later lie between their neighbours: a bigger one of
/// a kind is heavier, faster, stops later and turns slower.
#[test]
fn new_sizes_fit_in_between() {
    assert!(QUADS.windows(2).all(|w| DRONE_SPECS[w[0]].vis_scale < DRONE_SPECS[w[1]].vis_scale));
    println!("T {:<24} hover  top m/s  km/h  climb  roll  hovers  cruises min", "");
    let f = QUADS.map(|c| {
        let f = figures(c, 240.0);
        let (hover, cruise) = (lasts(c, 0.0, f[0]) / 60.0, lasts(c, 0.5, (f[0] * 1.15).min(1.0)) / 60.0);
        println!("T {:<24} {:.2} {:7.1} {:6.0} {:6.1} {:.3} {hover:6.1} {cruise:6.1}", DRONE_SPECS[c].name, f[0], f[1], f[1] * 3.6, f[2], f[3]);
        // docs/DRONES.md: what such builds really do
        assert!((0.25..0.5).contains(&f[0]) && (11.0..24.0).contains(&f[1]) && (22.0..52.0).contains(&f[2]), "class {c}: {f:?}");
        assert!((2.0..32.0).contains(&hover), "class {c} hovers {hover} min");
        f
    });
    // along each kind: whoops and ducted ones, open ones to 5", the big ones
    for kind in [&[0, 1, 14, 3, 15][..], &[2, 4, 16, 5], &[17, 7, 18, 8, 19], &[20, 21, 22, 23]] {
        for w in kind.windows(2) {
            let [a, b] = [w[0], w[1]].map(|c| f[QUADS.iter().position(|&q| q == c).unwrap()]);
            assert!(DRONE_SPECS[w[0]].mass < DRONE_SPECS[w[1]].mass, "{w:?}");
            assert!(b[3] >= a[3] - 0.003 && b[5] > a[5] && b[6] >= a[6] - 0.05, "{w:?}: {a:?} {b:?}");
            // small ones pull away better the bigger they are, big ones worse
            let up = if w[1] == 15 || kind[0] == 17 { b[2] <= a[2] + 0.3 } else { b[2] > a[2] || w[1] == 5 };
            assert!(up, "{w:?} climb: {} {}", a[2], b[2]);
        }
    }
}

/// The demo pilot has its trim from the small ones, and the bigger old quads
/// graze a hall now and then too: as good as these is what is asked for.
/// A light quad against a heavy one with propellers of the same size: slower,
/// a punch carries it less high, the wind takes it further, and its motors
/// follow the stick sooner.
#[test]
fn ultralights_feel_light() {
    let t = flat();
    for (light, heavy) in [(20, 4), (21, 15), (22, 16), (23, 5)] {
        let top = [light, heavy].map(|c| figures(c, 240.0)[1]);
        // half a second of full throttle, then coasting upwards
        let punch = [light, heavy].map(|c| {
            let mut d = quad(c, 60.0, 0.3);
            let mut high = 60.0f32;
            fly(&mut d, &t, 240.0, 5.0, 0.0, |s, d| { high = high.max(d.pos.y); [0.0, 0.0, 0.0, if s < 0.5 { 1.0 } else { 0.0 }] });
            high - 60.0
        });
        // hands off in the wind; and from 15 m/s, level
        let hover = [light, heavy].map(|c| figures(c, 240.0)[0]);
        let drift = [0, 1].map(|i| {
            let mut d = quad([light, heavy][i], 100.0, hover[i]);
            d.acro = false;
            fly(&mut d, &t, 120.0, 4.0, 5.0, |_, d| { (d.pos.y, d.vel.y) = (100.0, 0.0); [0.0, 0.0, 0.0, hover[i]] });
            d.pos.distance(Vec3::new(300.0, 100.0, 300.0))
        });
        println!("T {:<22} top {top:.1?} punch {punch:.1?} drift {drift:.1?}", DRONE_SPECS[light].name);
        assert!(DRONE_SPECS[light].motor_spool < DRONE_SPECS[heavy].motor_spool);
        assert!(drift[0] > 1.2 * drift[1], "class {light}: {punch:?} {drift:?}");
        // (the 3.5" one with ducts is slow itself)
        assert!(heavy == 15 || top[0] < 0.96 * top[1] && punch[0] < 0.95 * punch[1], "class {light}: {top:?} {punch:?}");
    }
}

#[test]
fn new_sizes_fly_courses_on_autopilot() {
    let _g = TEST_GLOBALS.lock().unwrap_or_else(|e| e.into_inner());
    // a short one through halls, and a wide one
    for (course, most) in [("PlantSprint", 5), ("ValleyLoop", 2)] {
        let mut w = load(places::QUARRY, Some(course));
        for c in WING_END..DRONE_SPECS.len() {
            w.gates = places::course(places::QUARRY, course).unwrap();
            let (time, hits, next) = lap_of(c, &mut w, false);
            println!("T class {c} {course}: {time:.1} s, {hits} hits, {next} of {} gates", w.gates.len());
            assert!(next == w.gates.len() && hits <= most && time < 180.0, "class {c} on {course}: {time:.1} s, {hits} hits, {next} of {} gates", w.gates.len());
        }
    }
    places::leave();
}

#[test]
fn wild_sticks_never_blow_a_quad_up() {
    let t = flat();
    for c in QUADS {
        for hz in [25.0, 60.0, 400.0] {
            let mut r = Rnd(77 + c as u32);
            let mut d = quad(c, 40.0, 0.5);
            let mut st = [0.0; 4];
            for i in 0..(40.0 * hz) as usize {
                if i % (hz * 0.3) as usize == 0 {
                    st = [r.pm(), r.pm(), r.pm(), r.next()].map(|v| (v * 1.5).clamp(-1.0, 1.0));
                    (st[3], d.acro) = (st[3].max(0.0), r.next() < 0.6);
                }
                (d.soc, d.pos.x, d.pos.z) = (1.0, 300.0, 300.0);
                d.update(1.0 / hz, st[0], st[1], st[2], st[3], 3.0, [1.4; 3], &mut [], &t, true, DRONE_SPECS[c]);
                d.collide_aabb_drone(Vec3::new(301.0, 6.0, 300.0), Vec3::new(0.6, 6.0, 4.0), DRONE_SPECS[c].vis_scale);
                assert!(d.pos.is_finite() && d.rot.is_finite() && d.vel.length() < 75.0 && (-1.0..700.0).contains(&d.pos.y), "class {c} at {hz} fps: {} {}", d.pos, d.vel);
            }
        }
    }
}

#[test]
fn the_same_sticks_fly_the_same_way_at_every_frame_rate() {
    let t = flat();
    for c in QUADS {
        let run = |hz: f32| {
            let mut d = quad(c, 100.0, 0.5);
            d.rpm = RPM_IDLE;
            fly(&mut d, &t, hz, 6.0, 1.0, |s, d| {
                d.acro = s < 3.0;
                let k = (s * 2.0 + 1e-3) as i32;
                [[-0.2, 0.0, 0.1][(k % 3) as usize], [0.3, -0.3][(k % 2) as usize], 0.2, if k % 4 == 0 { 0.8 } else { 0.55 }]
            });
            d.pos
        };
        let fine = run(1920.0);
        // (without VSYNC it can be many hundred)
        for hz in RATES.into_iter().chain([500.0, 1000.0, 3000.0]) {
            assert!(run(hz).distance(fine) < 0.35, "class {c} at {hz} fps: {} m off", run(hz).distance(fine));
        }
    }
}

/// Without VSYNC no frame is as long as the one before.
#[test]
fn a_changing_frame_rate_flies_the_same_way() {
    let t = flat();
    for c in QUADS {
        let run = |rates: &[f32]| {
            let mut d = quad(c, 100.0, 0.5);
            d.rpm = RPM_IDLE;
            let (mut at, mut i) = (0.0f64, 0);
            while at < 6.0 {
                d.soc = 1.0;
                d.batt_mah = 1e9;
                // (the sticks move twice a second, always at the same moment)
                let k = (at * 2.0 + 1e-6) as i32;
                let dt = (1.0 / rates[i % rates.len()] as f64).min((k + 1) as f64 / 2.0 - at).max(1e-5);
                d.acro = k < 6;
                let [p, r, th] = [[-0.2, 0.0, 0.1][(k % 3) as usize], [0.3, -0.3][(k % 2) as usize], if k % 4 == 0 { 0.8 } else { 0.55 }];
                d.update(dt as f32, p, r, 0.2, th, 1.0, [1.0; 3], &mut [], &t, true, DRONE_SPECS[c]);
                (at, i) = (at + dt, i + 1);
            }
            d.pos
        };
        let fine = run(&[1920.0]);
        for rates in [&[700.0f32, 90.0, 1500.0, 45.0, 300.0][..], &[60.0, 900.0], &[2500.0, 2500.0, 2500.0, 30.0]] {
            let off = run(rates).distance(fine);
            assert!(off < 0.35, "class {c} at {rates:?} fps: {off} m off");
        }
    }
}

#[test]
fn a_fall_with_idle_motors_ends_in_a_crash_at_every_frame_rate() {
    let t = flat();
    for hz in RATES {
        for k in 0..20 {
            let mut d = quad(5, 5.0 + k as f32 * 0.05, 0.0);
            fly(&mut d, &t, hz, 1.4, 0.0, |_, _| [0.0; 4]);
            assert_eq!(d.crashes, 1, "from {} m at {hz} fps", 5.0 + k as f32 * 0.05);
        }
    }
}

#[test]
fn a_wreck_comes_to_rest_the_same_way_at_every_frame_rate() {
    let t = flat();
    let run = |hz: f32| {
        let mut d = quad(5, 1.0, 0.5);
        d.vel = Vec3::new(0.0, -8.0, -20.0);
        let (mut turned, mut last) = (0.0f32, d.rot);
        fly(&mut d, &t, hz, 1.4, 0.0, |_, d| { turned += last.angle_between(d.rot); last = d.rot; [0.0; 4] });
        assert!(d.crash_t > 0.0 && d.vel.length() < 0.5);
        (300.0 - d.pos.z, turned)
    };
    let (far, turned) = run(1920.0);
    for hz in RATES {
        let (f, a) = run(hz);
        assert!((f - far).abs() < 0.5 && (a - turned).abs() < 0.3, "{hz} fps: slides {f} m of {far}, turns {a} rad of {turned}");
    }
}

#[test]
fn takes_off_as_soon_at_every_frame_rate() {
    let t = flat();
    for c in QUADS {
        let height = |hz: f32| {
            let mut d = quad(c, 0.06 * DRONE_SPECS[c].vis_scale, 0.0);
            fly(&mut d, &t, hz, 1.0, 0.0, |_, _| [0.0, 0.0, 0.0, 0.6]);
            d.pos.y
        };
        let fine = height(960.0);
        assert!(fine > 1.5, "class {c}: {fine} m after a second");
        for hz in RATES {
            assert!((height(hz) / fine - 1.0).abs() < 0.04, "class {c} at {hz} fps: {} m of {fine}", height(hz));
        }
    }
}
/// Fly at something at z = 300 from 4 m away and say where it ends.
fn ram(class: usize, hz: f32, v: f32, shift: f32, gates: &mut [Gate], mut hit: impl FnMut(&mut Drone, f32)) -> Drone {
    let t = flat();
    let mut d = quad(class, 50.0, 0.5);
    d.pos.z = 304.0 + shift * v / hz;
    d.vel.z = -v;
    for _ in 0..(9.0 / v * hz) as usize {
        d.update(1.0 / hz, 0.0, 0.0, 0.0, 0.42, 0.0, [1.0; 3], gates, &t, true, DRONE_SPECS[class]);
        hit(&mut d, DRONE_SPECS[class].vis_scale);
    }
    d
}

#[test]
fn nothing_solid_lets_a_fast_quad_through() {
    let stopped = |d: &Drone, what: &str, hz: f32, v: f32| {
        // a wreck may fall past a post
        let past = if what == "gate post" { 0.0 } else { 299.0 };
        assert!(d.crashes == 1 && d.pos.z > past && d.pos.y < 51.5, "{what} at {hz} fps and {v} m/s: {} crashes, at {}", d.crashes, d.pos);
    };
    for c in [0, 5, 8] {
        for hz in RATES {
            for v in [15.0f32, 30.0, 50.0] {
                for k in 0..7 {
                    let shift = k as f32 / 7.0;
                    let d = ram(c, hz, v, shift, &mut [], |d, vis| d.collide_aabb_drone(Vec3::new(300.0, 50.0, 300.0), Vec3::new(5.0, 9.0, 0.15), vis));
                    stopped(&d, "wall", hz, v);
                    let mut o = Obstacle::new(Vec3::new(300.0, 49.0, 300.0), 2.6, Species::Pine);
                    o.hp = f32::INFINITY;
                    let d = ram(c, hz, v, shift, &mut [], |d, vis| {
                        let was = d.vel;
                        // as the main loop does it
                        if o.collide_drone(d, vis) && (d.vel - was).length() > CRASH_GROUND_V {
                            d.crash((d.vel - was).length(), Vec3::Z);
                        }
                    });
                    stopped(&d, "tree", hz, v);
                    let mut g = [Gate { c: Vec3::new(302.2, 49.0, 300.0), yaw: std::f32::consts::PI, flash: 0.0, shape: 0 }];
                    stopped(&ram(c, hz, v, shift, &mut g, |_, _| ()), "gate post", hz, v);
                }
            }
        }
    }
}

#[test]
fn flying_past_a_wall_touches_nothing_and_grazing_it_slides_along() {
    for hz in RATES {
        let wall = |d: &mut Drone, vis: f32| d.collide_aabb_drone(Vec3::new(302.0, 50.0, 300.0), Vec3::new(1.5, 9.0, 3.0), vis);
        let mut free = ram(5, hz, 30.0, 0.0, &mut [], |_, _| ());
        let by = ram(5, hz, 30.0, 0.0, &mut [], wall);
        assert_eq!((by.pos, by.crashes), (free.pos, 0));
        // 1.5 m/s sideways into it is a bump, not a stop
        let t = flat();
        let mut d = quad(5, 50.0, 0.5);
        (d.pos, d.vel) = (Vec3::new(300.2, 50.0, 302.5), Vec3::new(1.5, 0.0, -30.0));
        free.vel = d.vel;
        fly(&mut d, &t, hz, 0.15, 0.0, |_, d| { wall(d, 0.92); [0.0, 0.0, 0.0, 0.5] });
        assert!(d.crashes == 0 && d.vel.x < 0.0 && d.vel.z < -24.0 && d.pos.z < 299.0, "{hz} fps: {} at {}", d.vel, d.pos);
    }
}

#[test]
fn a_quad_can_take_off_from_every_pad() {
    let ws: Vec<WorldEntry> = serde_json::from_str(WORLDS_JSON).unwrap();
    for e in &ws {
        for course in course_list(e) {
            let mut w = load(&e.world, (course != "FREESTYLE").then_some(course.as_str()));
            for c in [0, 5, 8] {
                let mut s = Sim::new(c, &w);
                s.wait(&mut w);
                let y = s.d.pos.y;
                s.d.acro = false;
                // the first metre: some start in a tunnel with a low roof
                for _ in 0..60 {
                    if s.d.pos.y <= y + 1.0 {
                        s.frame(&mut w, 1.0 / 60.0, [0.0, 0.0, 0.0, 0.6], 0.0, [1.0; 3]);
                    }
                }
                assert!(s.d.pos.y > y + 1.0 && s.d.crashes == 0, "{} {course} class {c}: from {y} to {}, {} crashes", e.world, s.d.pos.y, s.d.crashes);
            }
        }
    }
    voxel::leave();
}

#[test]
fn a_propeller_is_pushed_off_an_edge_the_same_way_all_over_the_map() {
    let t = flat();
    for at in [Vec3::new(0.0, 5.0, 0.0), Vec3::new(300.0, 50.0, 300.0), Vec3::new(-771.3, 31.7, 613.9), Vec3::new(1003.7, 80.1, -1207.3)] {
        for c in [0, 5, 8] {
            let vis = DRONE_SPECS[c].vis_scale;
            // the right front propeller reaches 2.5 cm (at size 1) over the edge
            let edge = (QUAD_ARM * std::f32::consts::FRAC_1_SQRT_2 + PROP_R - 0.025) * vis;
            let hub_z = -QUAD_ARM * std::f32::consts::FRAC_1_SQRT_2 * vis;
            // how fast the hub that touches is still going in
            let tip = |d: &Drone| (d.vel + (d.rot * d.spin).cross(d.prop_centers(vis)[1] - d.pos)).x;
            for turn in 0..8 {
                let mut d = quad(c, 0.0, 0.5);
                d.pos = at + Vec3::new(0.0, turn as f32 * 0.013, turn as f32 * 0.017);
                d.vel = Vec3::X;
                let mut post = quad(c, 0.0, 0.5);
                (post.pos, post.vel) = (d.pos, d.vel);
                let (wall, h) = (Vec3::new(at.x + edge + 1.0, at.y, d.pos.z + hub_z), Vec3::new(1.0, 4.0, 0.02 * vis));
                d.collide_aabb_drone(wall, h, vis);
                let moved = d.pos.x - at.x;
                assert!(moved < -0.015 * vis && moved > -0.05 * vis && tip(&d) < 0.1, "class {c} at {at}: wall moves it {moved}, {} m/s", tip(&d));
                // the same with the post of a gate
                let mut g = [Gate { c: Vec3::new(at.x + edge + BAR_R - 2.2, at.y - 1.0, d.pos.z + hub_z), yaw: std::f32::consts::PI, flash: 0.0, shape: 0 }];
                post.collide_gates(&mut g, &t, vis);
                let moved = post.pos.x - at.x;
                assert!(moved < -0.015 * vis && moved > -0.05 * vis && tip(&post) < 0.1, "class {c} at {at}: post moves it {moved}, {} m/s", tip(&post));
            }
        }
    }
}

/// Fly past the end of a wall with one arm in its way and say how far that
/// turns the quad at most.
fn clip(class: usize, hz: f32, v: f32, left: bool, shift: f32) -> (f32, Drone) {
    let t = flat();
    let vis = DRONE_SPECS[class].vis_scale;
    let side = if left { -1.0 } else { 1.0 };
    let mut d = quad(class, 50.0, power::autopilot_stick(&Drone { class, ..Drone::new() }, HOVER_TRM * 0.7));
    d.vel.z = -v;
    d.pos.z = 300.7 + shift * v / hz;
    let mut most = 0.0f32;
    fly(&mut d, &t, hz, 0.7 / v + 0.25, 0.0, |_, d| {
        d.collide_aabb_drone(Vec3::new(300.0 + side * (1.0 + 0.08 * vis), 50.0, 300.0), Vec3::new(1.0, 9.0, 0.15), vis);
        most = most.max(d.fwd().angle_between(Vec3::NEG_Z));
        [0.0, 0.0, 0.0, 0.4]
    });
    (most.to_degrees(), d)
}

#[test]
fn an_arm_that_hits_turns_the_quad_about_it() {
    for c in [0, 5, 6, 8] {
        let mean = |hz: f32, v: f32| (0..8).map(|k| clip(c, hz, v, false, k as f32 / 8.0).0).sum::<f32>() / 8.0;
        let fine = mean(960.0, 2.0);
        println!("class {c}: turned {:.0} deg at 1 m/s, {fine:.0} at 2, {}", mean(960.0, 1.0), RATES.map(|h| format!("{:.0} at {h}", mean(h, 2.0))).join(", "));
        assert!((10.0..125.0).contains(&fine), "class {c}: turned {fine} deg");
        for hz in RATES {
            assert!((mean(hz, 2.0) - fine).abs() < 0.25 * fine, "class {c} at {hz} fps: {} deg, {fine} in fine steps", mean(hz, 2.0));
        }
        // the arm that hit stays behind: right arm, nose to the right
        let (_, r) = clip(c, 240.0, 2.0, false, 0.0);
        let (_, l) = clip(c, 240.0, 2.0, true, 0.0);
        assert!(r.fwd().x > 0.1 && l.fwd().x < -0.1, "class {c}: noses at {} and {}", r.fwd(), l.fwd());
        // and it is over soon
        assert!(r.spin.length() < 1.5, "class {c}: still spins at {}", r.spin);
        // both arms at once: straight back
        let vis = DRONE_SPECS[c].vis_scale;
        let mut d = quad(c, 50.0, 0.4);
        (d.pos.z, d.vel.z) = (300.7, -2.0);
        fly(&mut d, &flat(), 240.0, 0.5, 0.0, |_, d| { d.collide_aabb_drone(Vec3::new(300.0, 50.0, 300.0), Vec3::new(4.0, 9.0, 0.15), vis); [0.0, 0.0, 0.0, 0.4] });
        assert!(d.vel.z > 0.0 && d.fwd().x.abs() < 0.1, "class {c}: {} facing {}", d.vel, d.fwd());
    }
}

/// Aircraft thrown at the rock and the buildings of the real places, at all
/// speeds and frame rates: none gets inside or through.
#[test]
fn nothing_flies_through_a_real_place() {
    let _g = TEST_GLOBALS.lock().unwrap_or_else(|e| e.into_inner());
    for name in places::WORLDS {
        if std::env::var("PL_ONLY").is_ok_and(|o| o != name) {
            continue;
        }
        let mut w = load(name, None);
        let gates = places::course(name, "").unwrap();
        let (mut runs, mut hits, mut bad) = (0, 0, Vec::new());
        for class in [5usize, 0, 8, 9, 12] {
            let mut rnd = Rnd(31 + class as u32);
            for run in 0..if std::env::var("PL_FULL").is_ok() { 1500 } else if name == places::PARIS { 500 } else { 300 } {
                // from somewhere along the course: that leads past everything
                let k = (rnd.next() * (gates.len() - 1) as f32) as usize;
                let from = gates[k].c.lerp(gates[k + 1].c, rnd.next()) + Vec3::Y * (1.2 + 30.0 * rnd.next().powi(3));
                let dir = Vec3::new(rnd.pm(), rnd.pm() * 0.5, rnd.pm()).normalize_or(Vec3::X);
                let far = places::ray(from, dir, 60.0).unwrap();
                if !(4.0..60.0).contains(&far) {
                    continue;
                }
                let mut s = Sim::new(class, &w);
                (s.d.on_pad, s.d.armed) = (false, true);
                s.d.pos = from + dir * (far - 9.0).max(0.0);
                s.d.vel = dir * (4.0 + 50.0 * rnd.next());
                s.d.rot = Quat::from_rotation_y(rnd.pm() * 3.0);
                s.d.acro = run % 2 == 0;
                if is_wing(class) {
                    s.d.rot = Quat::from_rotation_arc(Vec3::NEG_Z, dir);
                    (s.d.wing.phase, s.d.wing.air) = (wing::Phase::Air, s.d.vel.length());
                }
                (s.block_from, s.d.wing.prev, s.d.from) = (s.d.pos, s.d.pos, None);
                let dt = 1.0 / RATES[run % 4];
                let st = [rnd.pm(), rnd.pm(), rnd.pm(), rnd.next()];
                runs += 1;
                let (mut touched, mut sunk) = (false, 0);
                for _ in 0..(1.2 / dt) as usize {
                    let was = s.d.pos;
                    s.frame(&mut w, dt, st, 1.0, [1.0; 3]);
                    touched |= std::mem::take(&mut s.d.ev_bump) | std::mem::take(&mut s.d.ev_crash);
                    let p = s.d.pos;
                    if p.distance(was) > 5.0 {
                        break; // respawned
                    }
                    let up = if is_wing(class) { Vec3::ZERO } else { Vec3::Y * 0.05 };
                    // (a graze of the turf or a joint in the masonry is no depth)
                    let deep = [Vec3::ZERO, Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z].iter().all(|o| solid::is_solid(p + *o * 0.3));
                    // (a tree may push a wreck into a slope for one frame)
                    sunk = if deep { sunk + 1 } else { 0 };
                    if sunk > 1 || solid::stop_at(was + up, p + up).is_some() {
                        bad.push(format!("class {class} {:.0} Hz at {p:.2} from {was:.2} v {:.1} crashed {:.1}", 1.0 / dt, s.d.vel, s.d.crash_t));
                        break;
                    }
                }
                hits += touched as u32;
            }
        }
        println!("T {name}: {runs} throws, {hits} hits, {} through", bad.len());
        assert!(runs > 300 && hits * 2 > runs && bad.is_empty(), "{name}: {}\n{}", bad.len(), bad[..bad.len().min(25)].join("\n"));
    }
    places::leave();
}

/// Writes the courses of a map (src/places/route.rs) and tells how long the
/// demo pilot takes: COURSES=<world> cargo test make_courses -- --ignored
#[test]
#[ignore]
fn make_courses() {
    let world = std::env::var("COURSES").expect("COURSES: name of the map");
    let all: Vec<WorldEntry> = serde_json::from_str(WORLDS_JSON).unwrap();
    let e = all.iter().find(|w| w.world == world).unwrap();
    let mut w = load(&world, None);
    let (list, high, wet, file) = places::routes(&world, &|x, z| w.terr.height(x, z)).unwrap();
    let (mut out, mut times, mut bad) = (String::from("[\n"), Vec::new(), 0);
    for (name, at) in &list {
        let race = e.races.iter().any(|r| r == name);
        let mut done = None;
        // other spacings if the pilot touches something
        for space in if race { [27.0f32, 31.0, 23.0, 35.0, 20.0, 40.0, 17.0, 46.0, 52.0].as_slice() } else { [22.0, 19.0, 26.0, 16.0, 30.0, 14.0, 34.0].as_slice() } {
            let made = places::route::gates(at, *space, &|x, z| w.terr.height(x, z).max(wet.unwrap_or(-999.0)), high);
            match made {
                Err(e) => println!("{name} at {space}: {e}"),
                Ok(g) => {
                    let least = if race { 20 } else { 9 };
                    if !(least..=32).contains(&g.len()) {
                        println!("{name} at {space}: {} gates", g.len());
                        continue;
                    }
                    w.gates = places::gates_of(&g);
                    let (time, hits, next) = lap(&mut w);
                    println!("{name} at {space}: {time:.1} s, {hits} hits, {next} of {} gates", g.len());
                    if hits == 0 && next == g.len() {
                        done = Some((g, time));
                        break;
                    }
                }
            }
        }
        let Some((g, time)) = done else { bad += 1; println!("FAILED {name}"); continue };
        out += &format!("    (\"{name}\", &[{}]),\n", g.iter().map(|g| format!("({:?}, {:?}, {:?}, {})", g.0, g.1, g.2, g.3)).collect::<Vec<_>>().join(", "));
        times.push(format!("\"{name}\": {}", (time * 1.2 * 2.0).round() / 2.0));
    }
    assert_eq!(bad, 0);
    std::fs::write(file, out + "]\n").unwrap();
    std::fs::write(format!("target/{world}_times.json"), format!("{{{}}}", times.join(", "))).unwrap();
    places::leave();
}

/// How long the demo pilot takes for the races: `race_laps` in data/worlds.json,
/// to half a second. `cargo test --release demo_laps -- --ignored --nocapture`,
/// LAPS=<world> only for that one.
#[test]
#[ignore = "a table"]
fn demo_laps() {
    let only = std::env::var("LAPS").ok();
    let all: Vec<WorldEntry> = serde_json::from_str(WORLDS_JSON).unwrap();
    for e in all.iter().filter(|e| only.as_ref().is_none_or(|o| *o == e.world)) {
        for c in &e.races {
            let mut w = load(&e.world, Some(c));
            let way: f32 = w.gates.windows(2).map(|g| g[0].c.distance(g[1].c)).sum();
            let (mut time, mut hits, mut next) = lap(&mut w);
            let left = LEFT.get();
            // the whoop's pack doesn't last for the longest ones at the demo
            // pilot's pace
            let swap = next < w.gates.len();
            if swap {
                w = load(&e.world, Some(c));
                (time, hits, next) = lap_of(0, &mut w, true);
            }
            println!("L {}/{c}: {time:.1} s, {hits} hits, {next} of {} gates, {way:.0} m, pack {left:.2}{}", e.world, w.gates.len(), if swap { ", then a fresh one" } else { "" });
        }
    }
    voxel::leave();
    places::leave();
}

/// How long a pack lasts a 5" in freestyle, and what it draws: every six seconds
/// a punch of 0.8 s, a flip with the motors idling, a hard catch, then a fast
/// cruise; or the same twice as often.
#[test]
#[ignore = "a table"]
fn freestyle_pack() {
    let t = flat();
    let ap = |v: f32| power::autopilot_stick(&quad(5, 60.0, 0.3), v);
    for (name, every) in [("freestyle", 6.0f32), ("hard freestyle", 3.5)] {
        let mut d = quad(5, 60.0, 0.3);
        d.acro = false;
        (d.soc, d.batt_mah) = (1.0, DRONE_SPECS[5].batt_mah);
        let (mut s, mut peak, mut low) = (0.0f32, 0.0f32, 0.0);
        while d.soc > 0.0 && s < 1500.0 {
            let k = s % every;
            let hold = ap((HOVER_TRM + (30.0 - d.pos.y).max(-4.0) * 0.05 - d.vel.y * 0.12 + 0.12).clamp(0.05, 1.0));
            let (pit, rol, thr) = if k < 0.8 { (0.0, 0.0, 1.0) } else if k < 1.5 { (0.0, 1.0, 0.0) } else if k < 2.0 { (0.0, 0.0, ap(0.75)) } else { (-0.5, 0.0, hold) };
            d.acro = (0.8..1.5).contains(&k);
            (d.pos.x, d.pos.z) = (300.0, 300.0);
            d.update(1.0 / 120.0, pit, rol, 0.0, thr, 0.0, [1.0; 3], &mut [], &t, true, DRONE_SPECS[5]);
            s += 1.0 / 120.0;
            peak = peak.max(d.amps);
            if d.soc > 0.2 { low = s; }
        }
        println!("FREE {name}: 20 % left after {:.1} min, empty after {:.1} min, mean {:.0} A, peak {peak:.0} A, high {:.0}", low / 60.0, s / 60.0, 1.3 * 3600.0 / s, d.pos.y);
    }
}

/// Every race and challenge of the maps of the modern look: the demo pilot gets through all
/// gates without touching anything, and within the time a challenge asks for.
#[test]
fn new_maps_can_be_flown() {
    for m in places::WORLDS.into_iter().filter(|w| places::modern(w).is_some()) {
        can_be_flown(m);
    }
    places::leave();
}

/// The hints are for gates that are there, and for nobody else.
#[test]
fn demo_hints_are_for_their_own_gates() {
    let usual = demo_hint("", 0);
    assert_eq!(usual, DemoHint { slope: 0.0, fast: 16.0 });
    let all: Vec<WorldEntry> = serde_json::from_str(WORLDS_JSON).unwrap();
    let mut found = 0;
    for w in &all {
        for c in w.races.iter().chain(&w.challenges) {
            let key = format!("{}/{c}", w.world);
            let gates: Vec<usize> = (0..64).filter(|g| demo_hint(&key, *g) != usual).collect();
            if !gates.is_empty() {
                let course = places::course(&w.world, c).unwrap();
                assert!(gates.iter().all(|g| *g < course.len()), "{key}: {gates:?}");
                found += gates.len();
            }
            // a track of one's own there is another course
            assert!((0..64).all(|g| demo_hint(&format!("{key}{TRACK}"), g) == usual), "{key}");
        }
    }
    assert_eq!(found, DEMO_HINTS.len());
}

/// Medals never get shorter, so a quicker lap of the demo pilot stays unwritten.
const FASTER: f32 = 0.90;

fn can_be_flown(map: &str) {
    let all: Vec<WorldEntry> = serde_json::from_str(WORLDS_JSON).unwrap();
    let q = all.iter().find(|w| w.world == map).unwrap();
    let mut w = load(map, q.races.first().map(|r| r.as_str()));
    let mut wrong = Vec::new();
    for c in q.races.iter().chain(&q.challenges) {
        w.gates = places::course(map, c).unwrap();
        w.key = format!("{map}/{c}");
        let (time, hits, next) = lap(&mut w);
        println!("{c}: {time:.1} s, {hits} hits, {next} of {} gates", w.gates.len());
        if hits > 0 || next < w.gates.len() || q.challenge_targets.get(c).is_some_and(|t| time >= *t || time < t * 0.7) || q.race_laps.get(c).is_some_and(|t| time > t * 1.05 || time < t * FASTER) {
            wrong.push(format!("{c}: {time:.1} s, {hits} hits, {next} of {} gates", w.gates.len()));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// A fast plane that meets a steep bank of open ground hits it.
#[test]
fn planes_do_not_dive_into_steep_banks() {
    let mut w = load(places::ALPINE, None);
    let (mut met, mut deep) = (0, 0);
    let mut rnd = Rnd(77);
    for _ in 0..4000 {
        let p = Vec3::new(rnd.pm() * 380.0, 0.0, rnd.pm() * 380.0);
        if places::grade(p.x, p.z) < 0.9 {
            continue;
        }
        let e = 0.5;
        let up = Vec3::new(w.terr.height(p.x + e, p.z) - w.terr.height(p.x - e, p.z), 0.0, w.terr.height(p.x, p.z + e) - w.terr.height(p.x, p.z - e)).normalize();
        let from = p - up * 7.0 + Vec3::Y * (w.terr.height(p.x, p.z) + 0.3);
        if solid::is_solid(from) || from.y < w.terr.height(from.x, from.z) + 1.5 {
            continue;
        }
        let mut s = Sim::new(12, &w);
        (s.d.on_pad, s.d.armed) = (false, true);
        (s.d.pos, s.d.vel, s.d.rot) = (from, up * 36.0, Quat::from_rotation_arc(Vec3::NEG_Z, up));
        (s.d.wing.phase, s.d.wing.air) = (wing::Phase::Air, 36.0);
        (s.block_from, s.d.wing.prev, s.d.from) = (from, from, None);
        met += 1;
        for _ in 0..40 {
            let was = s.d.pos;
            s.frame(&mut w, 1.0 / 60.0, [0.0, 0.0, 0.0, 0.5], 1.0, [1.0; 3]);
            let p = s.d.pos;
            if p.distance(was) > 5.0 {
                break; // respawned
            }
            if p.y < w.terr.height(p.x, p.z) - 0.6 {
                deep += 1;
                break;
            }
        }
    }
    println!("T {met} banks, {deep} flown into");
    assert!(met > 60 && deep == 0, "{deep} of {met}");
    places::leave();
}
