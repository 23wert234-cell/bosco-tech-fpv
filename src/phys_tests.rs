//! Physics measured the way the game runs it: one call per frame, then the
//! collisions with everything around. `cargo test --release phys_ -- --ignored
//! --nocapture --test-threads=1` prints the speed, trace and flight tables.
use super::*;

struct World {
    gates: Vec<Gate>,
    terr: Terrain,
    lm: Vec<Landmark>,
    structs: Vec<Prop>,
    obs: Vec<Obstacle>,
    water: Vec<WaterRect>,
    kind: WorldKind,
}

fn load(name: &str, course: Option<&str>) -> World {
    let mut pal = palette_for(name);
    pal.open = course.is_none();
    pal.seed = course_seed(name, course.unwrap_or("FREESTYLE"));
    let mut gates = match course {
        None => Vec::new(),
        Some(c) => build_gates_for_course(name, c, pal.seed, c == "QuarryMaster", &pal.course),
    };
    for g in gates.iter_mut() {
        g.c.y += island_dome(name, g.c.x, g.c.z);
    }
    if name == voxel::WORLD {
        let (terr, pad, yaw) = voxel::enter(&mut gates);
        set_active_pad(pad, yaw);
        let lm = vec![voxel::sea()];
        return World { gates, terr, water: water_rects(&lm), lm, structs: Vec::new(), obs: Vec::new(), kind: pal.kind };
    }
    voxel::leave();
    let tex = Texture2D::from_miniquad_texture(miniquad::TextureId::from_raw_id(miniquad::RawId::OpenGl(0)));
    let (mut g, _, mut terr) = build_terrain(&tex, &tex, &pal);
    placement::settle_gates(&mut gates, &terr);
    let (pad, yaw) = pad_for_world(name, &gates, &terr);
    set_active_pad(pad, yaw);
    let mut lm = build_world_landmarks(&pal, &mut terr, &gates, pad);
    let structs = if pal.open { build_freestyle(pal.seed, &pal, &terr) } else { Vec::new() };
    nature::carve_lake(&mut terr, &mut g, &mut lm, &structs, &pal, &gates, pad);
    let obs = build_world_obstacles(pal.seed, &pal, &terr, &lm, &structs, &gates, pad);
    World { gates, water: water_rects(&lm), terr, lm, structs, obs, kind: pal.kind }
}

fn courses() -> Vec<(String, String)> {
    let ws: Vec<WorldEntry> = serde_json::from_str(WORLDS_JSON).unwrap();
    ws.iter()
        .map(|w| (w.world.clone(), course_list(w).into_iter().find(|c| c != "FREESTYLE").unwrap_or("Block_Run".into())))
        .collect()
}

struct Sim {
    d: Drone,
    time: f32,
    was_wet: bool,
    block_from: Vec3,
    spent: std::time::Duration,
}

impl Sim {
    fn new(class: usize, w: &World) -> Sim {
        let mut d = Drone::new();
        d.class = class;
        place_on_pad(&mut d, &w.terr);
        d.on_pad = false;
        Sim { block_from: d.pos, d, time: 0.0, was_wet: false, spent: Default::default() }
    }

    /// The physics part of the main loop.
    fn frame(&mut self, w: &mut World, dt: f32, [p, r, y, t]: [f32; 4], wind: f32, rate: [f32; 3]) {
        let d = &mut self.d;
        let spec = effective_drone_spec(DRONE_SPECS[d.class], wing::build_for(d.class, DroneBuild::default()));
        let begin = std::time::Instant::now();
        let agl = d.pos.y - w.terr.floor(d.pos);
        d.gust = gust_accel(self.time, wind, gust_exposure(w.kind), agl);
        d.batt_mah = spec.batt_mah;
        if is_wing(d.class) {
            wing::prepare(d, &wing::Scene { gates: &w.gates, terr: &w.terr, landmarks: &w.lm, structs: &w.structs, obstacles: &w.obs });
        }
        d.update(dt, p, r, y, t, wind, rate, &mut w.gates, &w.terr, true, spec);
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
        // NEAR-BEGIN
        for o in w.obs.iter_mut() {
            let pre = d.vel;
            if o.collide_drone(d, vis) {
                let dv = d.vel - pre;
                if dv.length() > CRASH_GROUND_V && d.crash_t <= 0.0 {
                    d.crash(dv.length(), dv.normalize_or_zero());
                }
            }
        }
        // NEAR-END
        if voxel::active() {
            let from = if self.block_from.distance(d.pos) < 6.0 { self.block_from } else { d.pos };
            d.collide_blocks(from, vis);
            self.block_from = d.pos;
        }
        // BOX-BEGIN
        for s in &w.structs {
            d.collide_aabb_drone(s.c, s.h, vis);
        }
        for l in &w.lm {
            if !is_water(l) {
                d.collide_aabb_drone(l.0, l.1 * 0.5, vis);
            }
        }
        // BOX-END
        self.spent += begin.elapsed();
        self.time += dt;
    }
}

/// The game's demo pilot for the quads.
fn demo(d: &mut Drone, gates: &[Gate], terr: &Terrain, last_pitch: f32) -> [f32; 4] {
    d.acro = false;
    if is_wing(d.class) {
        return wing::demo(d, gates, terr);
    }
    let gy = gates.get(d.next).map_or(3.0, |g| g.c.y + g.height() * 0.5);
    let thr = (HOVER_TRM + (gy - d.pos.y) * 0.25 - d.vel.y * 0.12 + last_pitch.abs() * 0.25).clamp(0.3, 1.0);
    let Some(g) = gates.get(d.next) else { return [0.0, 0.0, 0.0, thr] };
    let to = g.demo_aim(d.pos) - d.pos;
    let dist = to.x.hypot(to.z).max(0.5);
    let yaw = d.yaw();
    let err = ((-to.x).atan2(-to.z) - yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    let (f, r) = (Vec3::new(-yaw.sin(), 0.0, -yaw.cos()), Vec3::new(yaw.cos(), 0.0, -yaw.sin()));
    let want = (to.dot(r) * 0.8).clamp(-8.0, 8.0);
    [
        ((d.vel.dot(f) - (dist * 0.8).clamp(2.0, 16.0)) * 0.06).clamp(-0.9, 0.5),
        ((want - d.vel.dot(r)) * 0.06).clamp(-0.8, 0.8),
        (err * 2.0).clamp(-1.0, 1.0),
        thr,
    ]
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
                    let mut rnd = Rnd(77 + class as u32);
                    let (mut st, secs) = ([0.0f32; 4], 60);
                    let mut frame = 0;
                    for sec in 0..secs {
                        for _ in 0..60 {
                            if !free {
                                st = demo(&mut s.d, &w.gates, &w.terr, st[0]);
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
