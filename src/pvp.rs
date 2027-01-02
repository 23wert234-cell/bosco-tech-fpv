//! DOGFIGHT: guns, tracers, smoke, aiming mark and the fight's HUD. This game
//! decides what its shots hit on its own screen; the server decides whether
//! that counts and owns health, kills and rounds.
use super::*;
use crate::loadout::{look, tracer_color};
use crate::net::{proto::*, NetClient, PEER_SCALE};
use crate::trigger::{self, Auto, Switch};
use crate::wing::Scene;
use macroquad::audio::{load_sound_from_bytes, play_sound, PlaySoundParams, Sound};

/// COOL when they have overheated
const COOL_JAMMED: f32 = 0.22;
/// overheated guns are locked until here
const UNJAM: f32 = 0.35;
const TRACER_V: f32 = 500.0;
const MAX_TRACERS: usize = 160;
const MAX_PARTS: usize = 260;
const BLUE: Color = Color::new(0.55, 0.85, 1.0, 1.0);
const RED: Color = Color::new(1.0, 0.38, 0.28, 1.0);

/// Heat of the guns, 0..1. Long bursts lose accuracy and lock them.
#[derive(Default)]
pub struct Guns {
    /// index in GUNS
    pub kind: u8,
    pub heat: f32,
    pub jammed: bool,
    wait: f32,
    cool: f32,
}

impl Guns {
    pub fn of(kind: u8) -> Guns {
        Guns { kind, ..Guns::default() }
    }

    /// true: a shot leaves the guns
    pub fn step(&mut self, trigger: bool, dt: f32) -> bool {
        self.wait -= dt;
        self.cool -= dt;
        if self.cool <= 0.0 {
            self.heat = (self.heat - if self.jammed { COOL_JAMMED } else { COOL } * dt).max(0.0);
        }
        self.jammed &= self.heat > UNJAM;
        if !trigger || self.jammed || self.wait > 0.0 {
            return false;
        }
        // at a low frame rate the next shot comes a little early
        let g = gun(self.kind);
        // (after a pause two of a quick gun leave at once, but never of a slow one)
        let early = if g.dt > 0.1 { dt } else { g.dt };
        self.wait = self.wait.max(-early) + g.dt;
        self.heat = (self.heat + g.heat).min(1.0);
        self.jammed = self.heat >= 1.0;
        self.cool = COOL_WAIT;
        true
    }

    /// radians off the aim
    pub fn spread(&self) -> f32 {
        let (cold, hot) = gun(self.kind).spread;
        cold + hot * self.heat
    }

    /// Direction of a shot: off the aim by the spread times `x` and `y` (-1..1).
    pub fn scatter(&self, dir: Vec3, up: Vec3, x: f32, y: f32) -> Vec3 {
        let side = dir.cross(up).normalize_or(Vec3::X);
        (dir + (side * x + side.cross(dir) * y) * self.spread()).normalize()
    }
}

struct Tracer {
    a: Vec3,
    b: Vec3,
    /// metres flown, and at the last frame
    at: f32,
    was: f32,
    col: Color,
    /// what it strikes at the end: the ground or an aircraft
    metal: bool,
    gun: u8,
}

struct Part {
    p: Vec3,
    v: Vec3,
    age: f32,
    life: f32,
    /// radius at the start and at the end
    r: (f32, f32),
    col: Color,
    fall: f32,
}

pub struct Pvp {
    guns: Guns,
    left: bool,
    seed: u32,
    tracers: Vec<Tracer>,
    parts: Vec<Part>,
    /// where others were just shot down, for the explosion of one's choice
    pub wrecks: Vec<Vec3>,
    smoke: f32,
    /// time left of the hit marker, and whether it was a kill
    mark: (f32, bool),
    /// shot at from, seconds ago
    hurt: Vec<(Vec3, f32)>,
    /// where the guns point
    aim: Vec3,
    spawn: Option<Vec3>,
    auto: Auto,
    /// AUTO SHOOT is on and a radio steers
    is_auto: bool,
    switch: Switch,
    /// s others have been in their menu, unhurt
    away: std::collections::HashMap<u16, f32>,
    is_demo: bool,
    /// the way of a shot as it is drawn, 1 in the game (see range.rs)
    way: f32,
    /// one for each gun
    shot_snd: Vec<Option<Sound>>,
    hit_snd: Option<Sound>,
}

/// The turntable of the loadout page; it uses all of the above.
#[path = "range.rs"]
pub mod range;

/// Free way of a shot, up to `max`.
pub fn ray(sc: &Scene, from: Vec3, dir: Vec3, max: f32) -> f32 {
    let mut t = max;
    if voxel::active() {
        if voxel::is_solid(from) {
            return 0.0;
        }
        t = voxel::stop_at(from, from + dir * max).map_or(max, |p| p.distance(from));
    } else if let Some(free) = places::ray(from, dir, max) {
        t = free;
    } else {
        let under = |t: f32| {
            let p = from + dir * t;
            p.y < sc.terr.height(p.x, p.z)
        };
        let (mut a, mut b) = (0.0, 0.0);
        while b < max {
            b = (a + 1.0f32).min(max);
            if under(b) {
                for _ in 0..6 {
                    let m = (a + b) * 0.5;
                    if under(m) { b = m } else { a = m }
                }
                t = a;
                break;
            }
            a = b;
        }
    }
    let inv = dir.recip();
    let boxes = sc.landmarks.iter().map(|l| (l.0, l.1 * 0.5)).chain(sc.structs.iter().map(|s| (s.c, s.h)));
    for (c, h) in boxes {
        t = ray_aabb_hit(from, inv, c, h, t).unwrap_or(t);
    }
    let flat = vec2(dir.x, dir.z);
    for o in sc.obstacles.iter().filter(|o| !o.broken()) {
        let d = vec2(o.p.x - from.x, o.p.z - from.z);
        let near = d.dot(flat) / flat.length_squared().max(1e-6);
        let miss2 = (d - flat * near).length_squared();
        if miss2 < o.r * o.r {
            let at = near - ((o.r * o.r - miss2) / flat.length_squared().max(1e-6)).sqrt();
            let y = from.y + dir.y * at;
            if at > 0.0 && at < t && y < o.top() && y > o.p.y - o.r {
                t = at;
            }
        }
    }
    t
}

/// How far off the aim a shot still hits: the aircraft as large as it is
/// drawn, and a little more far away.
pub fn hit_radius(class: usize, dist: f32) -> f32 {
    let half = wing_model::half_size(class).map_or(0.0, |h| h.x * PEER_SCALE * 0.6);
    half.clamp(0.9, 2.0) + 0.008 * dist
}

/// The nearest of `targets` (id, position, class) on the first `max` metres:
/// its id and the point of the shot's line next to it.
pub fn first_hit(from: Vec3, dir: Vec3, max: f32, targets: impl Iterator<Item = (u16, Vec3, usize)>) -> Option<(u16, Vec3)> {
    let mut best: Option<(f32, u16)> = None;
    for (id, p, class) in targets {
        let t = (p - from).dot(dir);
        let near = (from + dir * t.clamp(0.0, max)).distance(p) < hit_radius(class, t);
        if t > 0.0 && near && best.is_none_or(|b| t < b.0) {
            best = Some((t, id));
        }
    }
    best.map(|(t, id)| (id, from + dir * t.min(max)))
}

/// Of all that left the barrel at once: whom most of it hit and how often,
/// and where. A shot is told as one, with one victim.
fn salvo(ends: &[(Vec3, Option<u16>)]) -> (Vec3, Option<u16>, u8) {
    let hits = |id: u16| ends.iter().filter(|e| e.1 == Some(id)).count();
    let best = ends.iter().filter_map(|e| Some((e.0, e.1?, hits(e.1?)))).reduce(|a, b| if b.2 > a.2 { b } else { a });
    best.map_or((ends[0].0, None, 1), |(to, id, n)| (to, Some(id), n as u8))
}

/// A free place on the ground for the next life. At the start of a round
/// everybody takes the one of their `seat`, later one far from the others.
fn spawn_point(sc: &Scene, pad: Vec3, seat: u32, others: Option<&[Vec3]>) -> Vec3 {
    let (ox, oz, sx, sz) = active_map_bounds();
    let free = |k: u32, r: f32| {
        // the golden angle spreads any number of seats
        let a = k as f32 * 2.399_963;
        let (x, z) = (pad.x + a.cos() * r, pad.z + a.sin() * r);
        let mut p = vec3(x, sc.terr.height(x, z), z);
        if places::active() {
            // the floor of a hall lies on the ground
            p.y = sc.terr.floor(p + Vec3::Y * 0.3);
        }
        let inside = x > ox + 15.0 && x < ox + sx - 15.0 && z > oz + 15.0 && z < oz + sz - 15.0;
        let clear = |c: Vec3, h: Vec3| {
            let d = (c - p).abs();
            d.x > h.x + 2.5 || d.z > h.z + 2.5 || c.y - h.y > p.y + 12.0 || c.y + h.y < p.y - 1.0
        };
        (inside
            && (p.y - pad.y).abs() < 30.0
            && sc.terr.normal(x, z).y > 0.85
            // not on a treetop or the edge of a block
            && (!solid::active() || [(1.5, 0.0), (-1.5, 0.0), (0.0, 1.5), (0.0, -1.5)].iter().all(|d| (sc.terr.height(x + d.0, z + d.1) - p.y).abs() < 1.1))
            && !(voxel::active() && p.y <= voxel::WATER_TOP)
            // nor in a house, under a bridge or in a river
            && places::blocks(p + Vec3::Y * 12.0, p + Vec3::Y * 1.7, 1.6, 1.0) != Some(true)
            && sc.landmarks.iter().all(|l| clear(l.0, l.1 * 0.5))
            && sc.structs.iter().all(|s| clear(s.c, s.h))
            && sc.obstacles.iter().all(|o| o.broken() || vec2(o.p.x - x, o.p.z - z).length() > o.r + 2.5))
        .then_some(p)
    };
    const RINGS: [f32; 5] = [70.0, 95.0, 50.0, 120.0, 30.0];
    let found = match others {
        // the next tries are other seats of a full room (32)
        None => (0..12).flat_map(|k| RINGS.map(|r| (seat + 32 * k, r))).find_map(|(k, r)| free(k, r)),
        Some(others) => {
            let room = |p: Vec3| others.iter().map(|o| o.distance(p)).fold(130.0, f32::min);
            let all = (0..15).flat_map(|k| RINGS.map(|r| (k + seat, r))).filter_map(|(k, r)| free(k, r));
            all.map(|p| (room(p), p)).reduce(|a, b| if b.0 > a.0 { b } else { a }).map(|b| b.1)
        }
    };
    found.unwrap_or_else(|| vec3(pad.x, sc.terr.height(pad.x, pad.z), pad.z))
}

/// Puts an aircraft on a starting place, turned away from the pad and as good
/// as new.
pub fn settle(d: &mut Drone, sc: &Scene, seat: u32, others: Option<&[Vec3]>) {
    let (pad, _) = active_pad();
    let p = spawn_point(sc, pad, seat, others);
    // an aeroplane stands on its launcher
    let up = (d.pos.y - sc.terr.height(d.pos.x, d.pos.z)).clamp(0.06, 5.0);
    d.pos = p + Vec3::Y * up;
    let turn = Quat::from_rotation_y((d.pos.x - pad.x).atan2(d.pos.z - pad.z) - d.yaw());
    (d.rot, d.vel) = (turn * d.rot, turn * d.vel);
    d.wing.prev = d.pos;
    d.from = None;
    d.repair();
}

/// Short noises made of filtered noise and a falling tone.
fn synth(dur: f32, tone: (f32, f32), noise: f32) -> Vec<u8> {
    let sr = 22050.0;
    let n = (sr * dur) as u32;
    let mut wav = b"RIFF".to_vec();
    wav.extend((36 + n * 2).to_le_bytes());
    wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0\x22\x56\0\0\x44\xac\0\0\x02\0\x10\0data");
    wav.extend((n * 2).to_le_bytes());
    let (mut rng, mut lp, mut ph) = (0x2545_f491u32, 0.0f32, 0.0f32);
    for i in 0..n {
        let u = i as f32 / n as f32;
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        lp += (rng as f32 / u32::MAX as f32 * 2.0 - 1.0 - lp) * (0.6 - 0.4 * u);
        ph += (tone.0 + (tone.1 - tone.0) * u) / sr;
        let v = (lp * noise + (ph * std::f32::consts::TAU).sin() * (1.0 - noise)) * (1.0 - u).powi(3) * (u * 40.0).min(1.0);
        wav.extend(((v.clamp(-1.0, 1.0) * 30000.0) as i16).to_le_bytes());
    }
    wav
}

/// Degrees from the nose up to where the camera and the guns look.
fn tilt_deg(class: usize, tilt: usize) -> f32 {
    if is_wing(class) { wing::CAM_TILTS[tilt] } else { CAM_TILTS[tilt] }
}

/// Direction of the camera and the guns: up from the nose by the camera tilt.
pub fn gun_dir(d: &Drone, tilt: usize) -> Vec3 {
    (d.fwd() + d.up() * tilt_deg(d.class, tilt).to_radians().tan()).normalize()
}

/// On the screen, if it is in front of the camera.
fn project(view: Mat4, p: Vec3) -> Option<Vec2> {
    let c = view * p.extend(1.0);
    (c.w > 0.01).then(|| vec2((c.x / c.w + 1.0) * 0.5 * screen_width(), (1.0 - c.y / c.w) * 0.5 * screen_height()))
}

fn alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, c.a * a)
}

impl Pvp {
    pub async fn new() -> Pvp {
        let mut shot_snd = Vec::new();
        for i in 0..GUNS.len() {
            let (dur, tone, noise) = look(i as u8).sound;
            shot_snd.push(load_sound_from_bytes(&synth(dur, tone, noise)).await.ok());
        }
        Pvp { shot_snd, hit_snd: load_sound_from_bytes(&synth(0.09, (1500.0, 900.0), 0.15)).await.ok(), ..Pvp::silent() }
    }

    pub fn silent() -> Pvp {
        Pvp {
            guns: Guns::default(),
            left: false,
            seed: 7,
            tracers: Vec::new(),
            parts: Vec::new(),
            wrecks: Vec::new(),
            smoke: 0.0,
            mark: (0.0, false),
            hurt: Vec::new(),
            aim: Vec3::ZERO,
            spawn: None,
            auto: Auto::default(),
            is_auto: false,
            switch: Switch::default(),
            away: Default::default(),
            is_demo: crate::hook::var_os("BOSCO_DEMO").is_some(),
            way: 1.0,
            shot_snd: vec![None],
            hit_snd: None,
        }
    }

    /// -1..1
    pub fn rnd(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / 8_388_608.0 - 1.0
    }

    pub fn rnd3(&mut self) -> Vec3 {
        vec3(self.rnd(), self.rnd(), self.rnd())
    }

    fn part(&mut self, p: Vec3, v: Vec3, life: f32, r: (f32, f32), col: Color, fall: f32) {
        if self.parts.len() < MAX_PARTS {
            self.parts.push(Part { p, v, age: 0.0, life, r, col, fall });
        }
    }

    fn sparks(&mut self, p: Vec3, n: usize, speed: f32) {
        for _ in 0..n {
            let v = self.rnd3() * speed + Vec3::Y * speed * 0.3;
            self.part(p, v, 0.45, (0.07, 0.02), Color::new(1.0, 0.75, 0.25, 1.0), 12.0);
        }
    }

    fn smoke(&mut self, p: Vec3, dark: f32) {
        let v = self.rnd3() * 0.5 + Vec3::Y * 1.2;
        let g = 0.42 - 0.3 * dark;
        self.part(p, v, 1.3, (0.16, 0.9), Color::new(g, g, g, 0.35 + 0.3 * dark), 0.0);
    }

    fn burst(&mut self, p: Vec3) {
        self.part(p, Vec3::ZERO, 0.3, (0.8, 3.2), Color::new(1.0, 0.7, 0.25, 0.9), 0.0);
        self.sparks(p, 22, 11.0);
        for _ in 0..8 {
            let q = p + self.rnd3() * 0.7;
            self.smoke(q, 1.0);
        }
    }

    pub fn tracer(&mut self, a: Vec3, b: Vec3, col: Color, metal: bool) {
        self.trace(a, b, col, metal, 0);
    }

    fn trace(&mut self, a: Vec3, b: Vec3, col: Color, metal: bool, gun: u8) {
        if self.tracers.len() < MAX_TRACERS {
            self.tracers.push(Tracer { a, b, at: 0.0, was: 0.0, col, metal, gun });
        }
    }

    /// To a new place: at the start of a round or after a crash.
    pub fn place(&mut self, d: &mut Drone, mp: &NetClient, sc: &Scene, start: bool) {
        let others = mp.positions();
        // of several equally good places not always the same one
        self.rnd();
        let first = if start { mp.seat() } else { (self.seed >> 8) % 1000 + (get_time() * 10.0) as u32 };
        settle(d, sc, first, (!start).then_some(&others[..]));
        // dev hook: always the same place
        if let Some(at) = env_vec3(&crate::hook::var("BOSCO_AT").unwrap_or_default()) {
            (d.pos, d.wing.prev) = (at, at);
        }
        eprintln!("mp: starting place {:.0} (pad {:.0})", d.pos, active_pad().0);
        self.spawn = Some(d.pos);
        self.guns = Guns::default();
        self.hurt.clear();
        self.auto.start();
        self.switch.step(true, false, false);
    }

    /// Dev hook BOSCO_DEMO: circles above the starting place, turns to the
    /// nearest pilot and shoots. True while the trigger is held.
    pub fn demo(&self, d: &mut Drone, mp: &NetClient, tilt: usize, dt: f32) -> bool {
        let Some(home) = self.spawn.filter(|_| self.is_demo && d.crash_t <= 0.0) else { return false };
        let a = get_time() as f32 * 0.6;
        d.vel = vec3(-a.sin(), 0.0, a.cos()) * 9.0;
        let to = home + vec3(a.cos() * 15.0, 18.0, a.sin() * 15.0);
        d.pos += (to - d.pos).clamp_length_max(14.0 * dt);
        d.on_pad = false;
        let near = |p: &Vec3| p.distance_squared(d.pos);
        let peers = mp.peers.values().filter_map(|p| p.now).filter(|n| n.flags & F_CRASHED == 0).map(|n| n.pos);
        let Some(t) = peers.min_by(|a, b| near(a).total_cmp(&near(b))) else { return false };
        let v = t - d.pos;
        let deg = tilt_deg(d.class, tilt);
        let want = orient((-v.x).atan2(-v.z), v.y.atan2(v.x.hypot(v.z)) - deg.to_radians(), 0.0);
        d.rot = d.rot.slerp(want, (30.0 * dt).min(1.0)).normalize();
        gun_dir(d, tilt).dot(v.normalize_or_zero()) > 0.9985 && self.guns.heat < 0.6
    }

    /// All that leaves the barrel at once: where it ends, and whom it hits.
    /// `sees` has the free way in a direction, and the targets.
    fn volley<T: Iterator<Item = (u16, Vec3, usize)>>(&mut self, at: Vec3, dir: Vec3, up: Vec3, sees: impl Fn(Vec3) -> (f32, T)) -> Vec<(Vec3, Option<u16>)> {
        let n = gun(self.guns.kind).pellets;
        let one = |_| {
            let (x, y) = (self.rnd(), self.rnd());
            let dir = self.guns.scatter(dir, up, x, y);
            let (free, targets) = sees(dir);
            let hit = first_hit(at, dir, free, targets);
            (hit.map_or(at + dir * free, |h| h.1), hit.map(|h| h.0))
        };
        (0..n).map(one).collect()
    }

    /// Tracers and muzzle flash; `size` is that of the aircraft.
    fn show_shot(&mut self, at: Vec3, dir: Vec3, up: Vec3, vel: Vec3, ends: Vec<(Vec3, Option<u16>)>, col: Color, size: f32) {
        // from two barrels beside and below the camera
        let (kind, side) = (self.guns.kind, dir.cross(up).normalize_or(Vec3::X));
        self.left = !self.left;
        let muzzle = at + (dir * 0.25 + side * if self.left { -0.12 } else { 0.12 } - up * 0.06) * size;
        for (to, hit) in ends {
            self.trace(muzzle, to, col, hit.is_some(), kind);
        }
        let size = if look(kind).wide > 2.0 || gun(kind).pellets > 1 { 2.0 * size } else { size };
        self.part(muzzle, vel, 0.05, (0.05 * size, 0.1 * size), Color::new(1.0, 0.85, 0.5, 0.9), 0.0);
    }

    /// The fire button of a radio: is it pressed, or only a switch that lies so?
    pub fn radio_button(&mut self, held: bool, ready: bool) -> bool {
        self.switch.step(held, ready, self.guns.jammed)
    }

    /// Everything for one frame. `trigger` is None while no shots are
    /// possible; with `auto` they also fire by themselves. Returns who shot us
    /// down, once.
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, mp: &mut NetClient, d: &Drone, tilt: usize, trigger: Option<bool>, auto: bool, sc: &Scene, dt: f32, vol: f32) -> Option<String> {
        let dir = gun_dir(d, tilt);
        let kind = mp.my_gun();
        let g = gun(kind);
        self.guns.kind = kind;
        let free = ray(sc, d.pos, dir, g.range);
        self.aim = d.pos + dir * free;
        let play = |s: Option<&Sound>, v: f32| {
            if let Some(s) = s.filter(|_| v * vol > 0.01) {
                play_sound(s, PlaySoundParams { looped: false, volume: v * vol });
            }
        };
        let there = |p: &net::Peer| p.now.filter(|n| n.flags & F_CRASHED == 0).map(|n| n.pos);
        self.is_auto = auto;
        self.away.retain(|id, _| mp.peers.contains_key(id));
        for (&id, p) in &mp.peers {
            let t = self.away.entry(id).or_default();
            *t = if p.now.is_some_and(|n| n.flags & F_MENU != 0) { *t + dt } else { 0.0 };
        }
        let aimed = auto && trigger.is_some() && mp.fighting() && {
            let all: Vec<_> = mp.peers.iter().filter_map(|(&id, p)| Some((id, there(p)?, p.class))).collect();
            trigger::aimed(sc, &self.guns, d.pos, dir, d.up(), free, &all, |id| trigger::fair(mp.vital(id), self.away[&id]))
        };
        let own = self.auto.step(&self.guns, aimed, mp.vital(mp.id).1 & V_SAFE != 0, dt);
        if self.guns.step(trigger == Some(true) || own, dt) {
            let ends = self.volley(d.pos, dir, d.up(), |dir| {
                let peers = mp.peers.iter().filter_map(|(&id, p)| Some((id, there(p)?, p.class)));
                (ray(sc, d.pos, dir, g.range), peers)
            });
            let (to, victim, n) = salvo(&ends);
            mp.fire(d.pos, to, victim, n);
            let dir = (to - d.pos).normalize_or(dir);
            self.show_shot(d.pos, dir, d.up(), d.vel, ends, mp.my_tracers(), 1.0);
            play(self.sound(kind), 0.5);
        }
        let mut down = None;
        // the loudest shot of the others, and its gun
        let mut heard = (0.0f32, 0);
        for m in std::mem::take(&mut mp.fight) {
            match m {
                S2C::Shots(l) => {
                    for (id, a, b) in l.into_iter().filter(|s| s.0 != mp.id) {
                        let (a, b) = (Vec3::from(a), Vec3::from(b));
                        // from where the aircraft is on this screen
                        let peer = mp.peers.get(&id);
                        let a = peer.and_then(|p| p.now).map_or(a, |n| n.pos);
                        let [kind, col] = peer.map_or([0; 2], |p| p.arms);
                        let col = tracer_color(col, false);
                        self.trace(a, b, col, false, kind);
                        // told is one line; the other pellets go beside it
                        let (dir, len) = ((b - a).normalize_or(Vec3::X), a.distance(b));
                        let guns = Guns::of(kind);
                        for _ in 1..gun(kind).pellets {
                            let way = guns.scatter(dir, Vec3::Y, self.rnd(), self.rnd());
                            self.trace(a, a + way * len, col, false, kind);
                        }
                        self.part(a, Vec3::ZERO, 0.06, (0.3, 0.5), Color::new(1.0, 0.8, 0.4, 0.9), 0.0);
                        let near = 1.0 - a.distance(d.pos) / 220.0;
                        if near > heard.0 {
                            heard = (near, kind);
                        }
                    }
                }
                S2C::Hurt { victim, by, from, .. } => {
                    if by == mp.id {
                        self.mark = (0.25, false);
                        play(self.hit_snd.as_ref(), 0.6);
                    }
                    self.away.remove(&victim);
                    if victim == mp.id {
                        self.hurt.push((from.into(), 0.0));
                        play(self.hit_snd.as_ref(), 0.35);
                    } else if let Some(n) = mp.peers.get(&victim).and_then(|p| p.now) {
                        self.sparks(n.pos, 4, 5.0);
                    }
                }
                S2C::Kill { victim, by, shot } => {
                    if by == mp.id {
                        self.mark = (0.7, true);
                        play(self.hit_snd.as_ref(), 0.9);
                    }
                    if victim == mp.id {
                        down = Some(mp.name_of(by).to_string()).filter(|_| shot);
                    } else if let Some(n) = mp.peers.get(&victim).and_then(|p| p.now) {
                        self.burst(n.pos);
                        if shot {
                            self.wrecks.push(n.pos);
                        }
                    }
                }
                _ => {}
            }
        }
        play(self.sound(heard.1), 0.35 * heard.0);
        self.smoke += dt;
        if self.smoke > 0.07 {
            self.smoke = 0.0;
            let mut bad: Vec<(Vec3, u8)> = mp.peers.iter().filter_map(|(id, p)| Some((p.now?.pos, mp.vital(*id).0))).collect();
            // one's own trail stays behind the camera
            bad.push((d.pos - d.vel * 0.05 - dir * 0.3, mp.vital(mp.id).0));
            for (p, hp) in bad.into_iter().filter(|b| (1..=40).contains(&b.1)) {
                self.smoke(p, if hp <= 20 { 1.0 } else { 0.4 });
                if hp <= 20 {
                    self.sparks(p, 1, 3.0);
                }
            }
        }
        self.mark.0 -= dt;
        self.effects(dt);
        down
    }

    /// Shot at from there.
    pub fn shot_at(&mut self, from: Vec3) {
        self.hurt.push((from, 0.0));
    }

    fn sound(&self, kind: u8) -> Option<&Sound> {
        self.shot_snd.get(kind as usize).or(self.shot_snd.first())?.as_ref()
    }

    #[cfg(test)]
    pub fn heat(&self) -> f32 {
        self.guns.heat
    }

    /// A single shot to listen to.
    pub fn sample(&self, kind: u8, volume: f32) {
        if let Some(s) = self.sound(kind).filter(|_| volume > 0.01) {
            play_sound(s, PlaySoundParams { looped: false, volume });
        }
    }

    pub fn bang(&self, volume: f32) {
        if let Some(s) = self.sound(0).filter(|_| volume > 0.01) {
            play_sound(s, PlaySoundParams { looped: false, volume });
        }
    }

    /// Moves tracers, sparks and smoke.
    pub fn effects(&mut self, dt: f32) {
        self.hurt.iter_mut().for_each(|h| h.1 += dt);
        self.hurt.retain(|h| h.1 < 1.2);
        for i in (0..self.tracers.len()).rev() {
            let t = &mut self.tracers[i];
            // drawn to its end before it goes
            let end = t.a.distance(t.b);
            t.was = t.at;
            t.at = (t.at + TRACER_V * self.way * dt).min(end);
            if t.was >= end {
                let t = self.tracers.swap_remove(i);
                if t.metal {
                    self.sparks(t.b, 3, 4.0);
                } else if t.a.distance(t.b) < (gun(t.gun).range - 1.0) * self.way {
                    let up = self.rnd3() * 0.6 + Vec3::Y * 1.5;
                    self.part(t.b, up, 0.5, (0.1, 0.45), Color::new(0.7, 0.66, 0.6, 0.55), 0.0);
                }
            }
        }
        for p in &mut self.parts {
            p.age += dt;
            p.v.y -= p.fall * dt;
            p.p += p.v * dt;
        }
        self.parts.retain(|p| p.age < p.life);
    }

    /// The server's protection lasts longer while still on the pad.
    pub fn flags(&self, d: &Drone) -> u8 {
        if self.spawn.is_some_and(|p| p.distance(d.pos) < 1.0) && d.crash_t <= 0.0 { F_ON_PAD } else { 0 }
    }

    /// Tracers, sparks and smoke, in one or two draw calls; inside the 3D pass.
    pub fn draw(&self, mp: Option<&NetClient>, eye: Vec3, sees: impl Fn(Vec3, f32) -> bool) {
        let mut m = Mesh { vertices: Vec::new(), indices: Vec::new(), texture: None };
        let mut disc = |p: Vec3, r: f32, mid: Color, rim: Color| {
            if !sees(p, r) {
                return;
            }
            if m.indices.len() > 4000 {
                draw_mesh(&m);
                m.vertices.clear();
                m.indices.clear();
            }
            let z = (eye - p).normalize_or(Vec3::Z);
            let x = z.any_orthonormal_vector() * r;
            let y = z.cross(x);
            let i = m.vertices.len() as u16;
            m.vertices.push(Vertex::new2(p, Vec2::ZERO, mid));
            for k in 0..8u16 {
                let (s, c) = (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                m.vertices.push(Vertex::new2(p + x * c + y * s, Vec2::ZERO, rim));
                m.indices.extend([i, i + 1 + k, i + 1 + (k + 1) % 8]);
            }
        };
        // far to near: the near ones write depth
        let mut parts: Vec<&Part> = self.parts.iter().collect();
        parts.sort_by(|a, b| b.p.distance_squared(eye).total_cmp(&a.p.distance_squared(eye)));
        for p in parts {
            let u = p.age / p.life;
            let c = alpha(p.col, 1.0 - u * u);
            disc(p.p, p.r.0 + (p.r.1 - p.r.0) * u, c, alpha(c, if p.fall > 0.0 { 0.5 } else { 0.0 }));
        }
        for (mp, (id, p)) in mp.iter().flat_map(|mp| mp.peers.iter().map(move |p| (mp, p))) {
            if let Some(n) = p.now.filter(|_| mp.vital(*id).1 & V_SAFE != 0) {
                disc(n.pos + Vec3::Y * 0.1, 1.5, alpha(BLUE, 0.05), alpha(BLUE, 0.45));
            }
        }
        for t in &self.tracers {
            let dir = (t.b - t.a).normalize_or_zero();
            let (a, b) = (t.a + dir * (t.at - look(t.gun).long * self.way).min(t.was).max(0.0), t.a + dir * t.at);
            // at least about two pixels wide
            let w = |p: Vec3| dir.cross(eye - p).normalize_or_zero() * (0.012 + 0.0016 * eye.distance(p)) * look(t.gun).wide;
            let (wa, wb) = (w(a), w(b));
            let i = m.vertices.len() as u16;
            m.vertices.extend([(a - wa, 0.0), (a + wa, 0.0), (b + wb, 1.0), (b - wb, 1.0)].map(|(p, k)| Vertex::new2(p, Vec2::ZERO, alpha(t.col, k))));
            m.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
        }
        if !m.indices.is_empty() {
            draw_mesh(&m);
        }
    }

    /// Where the shots come from: up is ahead.
    pub fn draw_hurt(&self, cam: &Camera3D, at: Vec3) {
        let (w, h) = (screen_width(), screen_height());
        let f = (cam.target - cam.position).normalize_or(Vec3::NEG_Z);
        let right = f.cross(cam.up).normalize_or(Vec3::X);
        let up = right.cross(f);
        for (from, age) in &self.hurt {
            let to = *from - at;
            let ahead = to.dot(f);
            let v = vec2(to.dot(right), -ahead - to.dot(up) * 0.3).normalize_or(vec2(0.0, 1.0));
            let (c, n) = (vec2(w, h) * 0.5 + v * 120.0, v.perp() * 34.0);
            let col = alpha(RED, 1.0 - age / 1.2);
            draw_triangle(c + v * 16.0, c + n, c - n, col);
            let a = (0.3 - age) * 1.2;
            if a > 0.0 {
                draw_rectangle_lines(0.0, 0.0, w, h, 26.0, alpha(RED, a));
            }
        }
    }

    pub fn draw_hud(&self, mp: &NetClient, cam: &Camera3D, d: &Drone, fire: &str) {
        let (w, h) = (screen_width(), screen_height());
        let view = cam.matrix();
        let (hp, flags) = mp.vital(mp.id);
        // health above the others' names
        for (id, p) in &mp.peers {
            let Some(n) = p.now.filter(|n| n.flags & F_CRASHED == 0) else { continue };
            let dist = n.pos.distance(cam.position);
            if let Some(at) = project(view, n.pos + Vec3::Y * 1.6).filter(|_| dist < 400.0) {
                let (hp, safe) = mp.vital(*id);
                bar(at.x - 20.0, at.y - 38.0, 40.0, 5.0, hp as f32 / HP_FULL, if safe & V_SAFE != 0 { BLUE } else { health_col(hp) });
            }
        }
        if d.crash_t > 0.0 {
            return;
        }
        // the mark sits where the shots end, whatever the camera's tilt or place
        if let Some(p) = project(view, self.aim) {
            let col = if self.guns.jammed { RED } else { Color::new(0.75, 1.0, 0.8, 0.95) };
            // hovering in the chase view they point above the screen
            let c = p.clamp(vec2(30.0, 44.0), vec2(w - 30.0, h - 30.0));
            if p.distance(c) > 1.0 {
                let v = (p - c).normalize();
                draw_triangle(c + v * 36.0, c + v * 24.0 + v.perp() * 9.0, c + v * 24.0 - v.perp() * 9.0, col);
            }
            let gap = 7.0 + 900.0 * self.guns.spread();
            let lines = [vec2(1.0, 0.0), vec2(-1.0, 0.0), vec2(0.0, 1.0), vec2(0.0, -1.0)];
            for (wide, col) in [(4.0, Color::new(0.0, 0.0, 0.0, 0.6)), (2.0, col)] {
                for l in lines {
                    let (a, b) = (c + l * gap, c + l * (gap + 9.0));
                    draw_line(a.x, a.y, b.x, b.y, wide, col);
                }
                draw_circle(c.x, c.y, wide * 0.6, col);
            }
            if self.mark.0 > 0.0 {
                let (r, col) = if self.mark.1 { (18.0, RED) } else { (12.0, WHITE) };
                for l in lines {
                    let l = (l + l.perp()) * 0.7;
                    let (a, b) = (c + l * r * 0.5, c + l * (r + 4.0));
                    draw_line(a.x, a.y, b.x, b.y, 3.0, col);
                }
            }
        }
        self.draw_hurt(cam, d.pos);
        let (x, y) = (w * 0.5 - 100.0, h * 0.655);
        bar(x, y, 200.0, 9.0, hp as f32 / HP_FULL, health_col(hp));
        heat_bar(x, y + 15.0, 200.0, &self.guns);
        hud_text(&hp.to_string(), x + 208.0, y + 10.0, 18.0, health_col(hp));
        if self.is_auto {
            hud_text("AUTO", x - 44.0, y + 24.0, 17.0, Color::new(0.45, 1.0, 0.6, 1.0));
        }
        if let Some(t) = mp.gun_note() {
            hud_text(&t, x + 208.0, y + 25.0, 14.0, mp.my_tracers());
        }
        let note = if self.guns.jammed {
            Some(("GUNS OVERHEATED".to_string(), RED))
        } else if flags & V_SAFE != 0 && mp.fighting() {
            // (AUTO SHOOT waits for the end of it)
            let what = if self.is_auto { "PROTECTED, THEN AUTO SHOOT" } else { "PROTECTED UNTIL YOU SHOOT" };
            Some((if touch::on() { what.into() } else { format!("{what}  -  [{fire}] FIRE") }, BLUE))
        } else {
            None
        };
        if let Some((t, col)) = note {
            let tw = measure_text(&t, None, 17, 1.0).width;
            hud_text(&t, (w - tw) * 0.5, y - 9.0, 17.0, col);
        }
    }
}

const HP_FULL: f32 = 100.0;

pub fn health_col(hp: u8) -> Color {
    match hp {
        0..=20 => RED,
        21..=50 => Color::new(1.0, 0.78, 0.25, 1.0),
        _ => Color::new(0.45, 1.0, 0.6, 1.0),
    }
}

pub fn bar(x: f32, y: f32, w: f32, h: f32, k: f32, col: Color) {
    draw_rectangle(x - 1.5, y - 1.5, w + 3.0, h + 3.0, Color::new(0.0, 0.0, 0.0, 0.55));
    draw_rectangle(x, y, w * k.clamp(0.0, 1.0), h, col);
}

fn heat_bar(x: f32, y: f32, w: f32, g: &Guns) {
    bar(x, y, w, 5.0, g.heat, if g.jammed { RED } else { Color::new(1.0, 0.7, 0.25, 1.0) });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat() -> Terrain {
        Terrain { h: vec![0.0; 161 * 161] }
    }

    fn scene<'a>(terr: &'a Terrain, landmarks: &'a [Landmark], structs: &'a [Prop]) -> Scene<'a> {
        Scene { gates: &[], terr, landmarks, structs, obstacles: &[] }
    }

    #[test]
    fn guns_overheat_when_the_trigger_is_held() {
        // the same at any frame rate
        for fps in [30, 60, 144] {
            let mut g = Guns::default();
            let dt = 1.0 / fps as f32;
            let first = (0..fps * 2).filter(|_| g.step(true, dt)).count();
            assert!((19..=21).contains(&first), "{fps}: {first}");
            for _ in 0..fps {
                g.step(true, dt);
            }
            assert!(g.jammed && !g.step(true, dt));
            for _ in 0..fps * 5 / 2 {
                g.step(false, dt);
            }
            assert!(!g.jammed && g.step(true, dt), "{fps}: {}", g.heat);
            // bursts with pauses get more shots out than holding it
            let run = |on: &dyn Fn(f32) -> bool| {
                let mut g = Guns::default();
                (0..fps * 120).filter(|i| g.step(on(*i as f32 * dt), dt)).count()
            };
            let (held, bursts) = (run(&|_| true), run(&|t| t % 1.3 < 0.5));
            assert!(bursts > held + 30 && bursts < 540, "{fps}: {bursts} {held}");
        }
    }

    /// Two shells at once after a pause would be most of a kill.
    #[test]
    fn a_slow_gun_waits_after_every_shot() {
        for (i, g) in GUNS.iter().enumerate().filter(|g| g.1.dt > 0.1) {
            for fps in [30, 60, 144] {
                let (dt, mut guns) = (1.0 / fps as f32, Guns::of(i as u8));
                (0..fps * 5).for_each(|_| _ = guns.step(false, dt));
                let at: Vec<f32> = (0..fps * 3).filter(|_| guns.step(true, dt)).map(|i| i as f32 * dt).collect();
                assert!(at.len() > 5 && at.windows(2).all(|w| w[1] - w[0] > g.dt - 1.01 * dt), "{} {fps}: {at:?}", g.name);
            }
        }
    }

    #[test]
    fn terrain_buildings_and_blocks_stop_shots() {
        let t = flat();
        let from = vec3(0.0, 10.0, 0.0);
        assert_eq!(ray(&scene(&t, &[], &[]), from, Vec3::NEG_Z, 250.0), 250.0);
        let d = vec3(0.0, -1.0, -1.0).normalize();
        assert!((ray(&scene(&t, &[], &[]), from, d, 250.0) - 14.14).abs() < 0.05);
        let house = [(vec3(0.0, 10.0, -50.0), vec3(20.0, 20.0, 10.0), WHITE)];
        let s = scene(&t, &house, &[]);
        assert!((ray(&s, from, Vec3::NEG_Z, 250.0) - 45.0).abs() < 0.01);
        assert_eq!(ray(&s, from, Vec3::Z, 250.0), 250.0);
        let wall = [Prop { c: vec3(0.0, 10.0, -20.0), h: vec3(5.0, 5.0, 1.0), col: WHITE }];
        assert!((ray(&scene(&t, &house, &wall), from, Vec3::NEG_Z, 250.0) - 19.0).abs() < 0.01);
        let (blocks, pad, _) = voxel::enter(&mut []);
        let hit = ray(&scene(&blocks, &[], &[]), pad + Vec3::Y * 3.0, Vec3::NEG_Y, 250.0);
        voxel::leave();
        assert!((2.5..3.1).contains(&hit), "{hit}");
    }

    #[test]
    fn the_nearest_aircraft_in_the_line_of_fire_is_hit() {
        let at = |z: f32, x: f32| vec3(x, 5.0, z);
        let l = [(1, at(-80.0, 0.5), 5), (2, at(-40.0, 0.5), 5), (3, at(-20.0, 3.0), 5), (4, at(10.0, 0.0), 5)];
        let from = at(0.0, 0.0);
        let hit = |max: f32| first_hit(from, Vec3::NEG_Z, max, l.into_iter());
        assert_eq!(hit(250.0), Some((2, at(-40.0, 0.0))));
        assert_eq!(hit(30.0), None, "a wall in front of it");
        // what the server allows is more than what counts as a hit here
        for d in [5.0, 100.0, 250.0, 400.0] {
            assert!((0..DRONE_SPECS.len()).all(|c| hit_radius(c, d) < 4.0 + 0.01 * d));
        }
    }

    #[test]
    fn a_salvo_counts_for_whom_it_hit_most() {
        let at = |x: f32| vec3(x, 0.0, 0.0);
        assert_eq!(salvo(&[(at(1.0), None), (at(2.0), None)]), (at(1.0), None, 1));
        assert_eq!(salvo(&[(at(1.0), None), (at(2.0), Some(4)), (at(3.0), Some(9)), (at(4.0), Some(9))]), (at(3.0), Some(9), 2));
        assert_eq!(salvo(&[(at(5.0), Some(1))]), (at(5.0), Some(1), 1));
    }

    #[test]
    fn guns_point_where_the_camera_looks() {
        let mut d = Drone::new();
        d.class = 5;
        // flying forward the camera is level when the pitch equals its tilt
        d.rot = orient(0.0, -CAM_TILTS[3].to_radians(), 0.0);
        assert!(gun_dir(&d, 3).distance(Vec3::NEG_Z) < 1e-4);
        d.rot = Quat::IDENTITY;
        assert!((gun_dir(&d, 3).y - 0.5).abs() < 1e-4);
        d.class = 6;
        assert!(!is_wing(6) || gun_dir(&d, 0).distance(Vec3::NEG_Z) < 1e-4);
    }

    #[test]
    fn pilots_start_apart_and_come_back_far_from_the_others() {
        let t = flat();
        let pond = [(vec3(70.0, 0.0, -430.0), vec3(60.0, 1.0, 60.0), BLUE)];
        let s = scene(&t, &pond, &[]);
        let pad = vec3(0.0, 0.0, -430.0);
        let p: Vec<Vec3> = (1..9).map(|k| spawn_point(&s, pad, k, None)).collect();
        for (i, a) in p.iter().enumerate() {
            assert!(!((a.x - 70.0).abs() < 32.0 && (a.z + 430.0).abs() < 32.0), "in the pond: {a}");
            assert!(p[..i].iter().all(|b| b.distance(*a) > 15.0), "{p:?}");
        }
        let others = [vec3(80.0, 5.0, -430.0), vec3(0.0, 5.0, -500.0)];
        let q = spawn_point(&s, pad, 1, Some(&others));
        assert!(others.iter().all(|o| o.distance(q) > 100.0), "{q}");
        // and on blocks: dry, everybody somewhere else
        let (blocks, pad, _) = voxel::enter(&mut []);
        let s = scene(&blocks, &[], &[]);
        let p: Vec<Vec3> = (1..33).map(|k| spawn_point(&s, pad, k, None)).collect();
        let again = spawn_point(&s, pad, 1, Some(&p[..2]));
        voxel::leave();
        assert!(p.iter().chain([&again]).all(|a| a.y > voxel::WATER_TOP && a.distance(pad) > 20.0), "{p:?}");
        assert!((0..32).all(|i| (0..i).all(|k| p[i].distance(p[k]) > 4.0)), "{p:?}");
    }
}
