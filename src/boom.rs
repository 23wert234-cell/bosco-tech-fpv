//! Explosion looks. A type only changes what is seen and heard: blast radius,
//! crater, damage and score live in main.rs and never ask for it.
//!
//! `Fx::start(type, position, ..)` sets one off. Everything an explosion will
//! ever show is put into one particle pool at that moment, late parts with a
//! negative age, so nothing is allocated while it plays. All particles are
//! sorted and drawn with one material: premultiplied alpha lets smoke and
//! light share a draw call.
use super::*;

/// `menu_sub` of OPTIONS > EXPLOSIONS
pub const MENU: usize = loadout::KAMIKAZE + 1;

// ---- types ----

/// Ids are stable: they are saved and fit into one byte of a message.
pub const CLASSIC: u8 = 0;
pub const MUSHROOM: u8 = 1;
pub const FIREBALL: u8 = 2;
pub const SHOCKWAVE: u8 = 3;
pub const CLUSTER: u8 = 4;
pub const FIREWORKS: u8 = 5;
pub const PLASMA: u8 = 6;
pub const CONFETTI: u8 = 7;
pub const BLOCKY: u8 = 8;
pub const KINDS: usize = 9;
/// Only a setting: `Fx::choice` turns it into one of the ids above.
pub const RANDOM: u8 = 255;

const NAMES: [&str; KINDS] =
    ["CLASSIC", "MUSHROOM CLOUD", "FIREBALL", "SHOCKWAVE", "CLUSTER", "FIREWORKS", "PLASMA", "CONFETTI", "BLOCKY"];

pub fn name(kind: u8) -> &'static str {
    NAMES.get(kind as usize).copied().unwrap_or("RANDOM")
}

/// An id from outside (a file, a message): unknown ones look classic.
fn known(kind: u8) -> u8 {
    if (kind as usize) < KINDS { kind } else { CLASSIC }
}

/// EXPLOSION SIZE: how much larger the picture is. Only the picture.
pub const SIZE_NAMES: [&str; 4] = ["SMALL", "NORMAL", "LARGE", "HUGE"];
const SIZES: [f32; 4] = [0.65, 1.0, 1.45, 2.0];
const NORMAL: u8 = 1;
/// The largest picture where others fly: it may not hide them.
const MP_SIZE: f32 = 1.3;

/// What a pilot chose for one explosion: two bytes for a message.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Style {
    pub kind: u8,
    /// index into SIZE_NAMES
    pub size: u8,
}

impl Style {
    /// The explosion the game always had.
    #[cfg(test)]
    pub const PLAIN: Style = Style { kind: CLASSIC, size: NORMAL };

    /// From outside: unknown types look classic, unknown sizes normal.
    pub fn known(self) -> Style {
        Style { kind: known(self.kind), size: if (self.size as usize) < SIZES.len() { self.size } else { NORMAL } }
    }
}

// ---- settings ----

/// Particle level at which CLASSIC looks as it always did.
const HIGH: u8 = 2;

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(default)]
pub struct Prefs {
    /// EXPLOSION TYPE: an id or RANDOM
    pub kind: u8,
    /// EXPLOSION SIZE, index into SIZE_NAMES
    pub size: u8,
    /// EXPLOSION PARTICLES, index into QUALITY_TIER_NAMES
    pub parts: u8,
    /// REDUCED FLASHES
    pub soft: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs { kind: CLASSIC, size: NORMAL, parts: HIGH, soft: false }
    }
}

impl Prefs {
    pub fn clamped(self) -> Self {
        let s = Style { kind: self.kind, size: self.size }.known();
        let kind = if self.kind == RANDOM { RANDOM } else { s.kind };
        Prefs { kind, size: s.size, parts: self.parts.min(QUALITY_TIER_NAMES.len() as u8 - 1), soft: self.soft }
    }
    /// The rows of the EXPLOSIONS menu.
    pub fn rows(&self) -> Vec<String> {
        vec![
            format!("EXPLOSION TYPE {}", name(self.kind)),
            format!("EXPLOSION SIZE {}", SIZE_NAMES[self.size as usize]),
            format!("EXPLOSION PARTICLES {}", QUALITY_TIER_NAMES[self.parts as usize]),
            format!("REDUCED FLASHES {}", if self.soft { "ON" } else { "OFF" }),
        ]
    }
    /// Change one of the rows.
    pub fn cycle(&mut self, row: usize, dir: i32) {
        let turn = |v: u8, n: usize| (v as i32 + dir).rem_euclid(n as i32) as u8;
        match row {
            0 => {
                // RANDOM comes after the last type
                let i = turn(self.kind.min(KINDS as u8), KINDS + 1);
                self.kind = if i as usize == KINDS { RANDOM } else { i };
            }
            1 => self.size = turn(self.size, SIZE_NAMES.len()),
            2 => self.parts = turn(self.parts, QUALITY_TIER_NAMES.len()),
            3 => self.soft = !self.soft,
            _ => {}
        }
    }
}

thread_local! {
    // read wherever options are saved, so it need not pass through every call
    static PREFS: std::cell::Cell<Prefs> = std::cell::Cell::new(Prefs::default());
}

pub fn prefs() -> Prefs {
    PREFS.with(|p| p.get())
}

pub fn set_prefs(p: Prefs) {
    PREFS.with(|c| c.set(p.clamped()));
}

pub fn edit_prefs(f: impl FnOnce(&mut Prefs)) {
    let mut p = prefs();
    f(&mut p);
    set_prefs(p);
}

// ---- pool ----

/// Never more particles alive than this, per level of EXPLOSION PARTICLES.
const CAPS: [usize; 4] = [1000, 2000, 3500, 6000];
/// room for one more explosion before the others are thinned out
const SPARE: usize = 1600;
/// Smoke may cover the whole picture this many times over, per level. Beyond
/// that some puffs are left out: behind so many others nobody misses them.
const FILL: [f32; 4] = [4.0, 7.0, 11.0, 17.0];
const MAX_BOOMS: usize = 12;
const MAX_RINGS: usize = 32;
const MAX_MARKS: usize = 8;
const MARK_LIFE: f32 = 40.0;
const COUNT_K: [f32; 4] = [0.35, 0.65, 1.0, 1.7];
/// fewer puffs are drawn bigger, so the shape stays closed
const SIZE_K: [f32; 4] = [1.38, 1.14, 1.0, 0.90];
const RING_SEG: usize = 48;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Look {
    /// smoke, dust or fire
    Puff(u8),
    Glow,
    /// thin glowing shell
    Shell,
    /// streak along the flight path, `k[0]` seconds long
    Spark,
    /// glow `k[0]` times as high as wide
    Streak,
    Cube,
    /// tumbling paper, `k[0]` times as long as wide
    Flake,
    /// paper streamer, `k[0]` long
    Ribbon,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum How {
    Fly,
    /// along the ground, `k[0]` above it and rising `k[1]` m/s
    Hug,
    Still,
    /// rolling ring of the mushroom: angle around, angle in the roll, share of its radius
    Cap,
    /// share of the height, angle, share of the radius
    Stem,
    /// widening ring around the stem: angle, share of the height, radius from, to
    Halo,
}

#[derive(Clone, Copy, Debug)]
struct Part {
    p: Vec3,
    v: Vec3,
    /// negative until it appears
    age: f32,
    life: f32,
    grav: f32,
    drag: f32,
    /// share of the wind that carries it
    wind: f32,
    s0: f32,
    s1: f32,
    rot: f32,
    spin: f32,
    c0: [f32; 3],
    c1: [f32; 3],
    a: f32,
    /// seconds to appear
    fade_in: f32,
    /// 0..1 of the life at which it starts to break up
    hold: f32,
    heat: f32,
    /// seconds in which the heat falls to a third
    cool: f32,
    /// 0 covers what is behind it, 1 only adds light
    add: f32,
    /// takes the light of the scene instead of glowing
    lit: bool,
    ground: f32,
    look: Look,
    how: How,
    k: [f32; 4],
    slot: u8,
}

impl Part {
    fn new(look: Look, p: Vec3, life: f32, s0: f32, s1: f32) -> Part {
        Part {
            p,
            v: Vec3::ZERO,
            age: 0.0,
            life,
            grav: 0.0,
            drag: 0.0,
            wind: 0.0,
            s0,
            s1,
            rot: 0.0,
            spin: 0.0,
            c0: [1.0; 3],
            c1: [1.0; 3],
            a: 1.0,
            fade_in: 0.0,
            hold: 0.35,
            heat: 0.0,
            cool: 1.0,
            add: 0.0,
            lit: matches!(look, Look::Puff(_) | Look::Cube | Look::Flake | Look::Ribbon),
            ground: NO_GROUND,
            look,
            how: How::Fly,
            k: [0.0; 4],
            slot: 0,
        }
    }
    fn col(mut self, a: [f32; 3], b: [f32; 3]) -> Part {
        (self.c0, self.c1) = (a, b);
        self
    }
    /// Turn a particle laid out at normal size into one `k` times as large
    /// that plays `slow` times as long.
    fn grow(&mut self, foot: Vec3, k: f32, slow: f32) {
        self.p = foot + (self.p - foot) * k;
        self.v *= k / slow;
        for t in [&mut self.age, &mut self.life, &mut self.fade_in, &mut self.cool] {
            *t *= slow;
        }
        self.drag /= slow;
        self.spin /= slow;
        self.grav *= k / (slow * slow);
        // paper only grows a little, there is more of it to see anyway
        let s = if matches!(self.look, Look::Flake | Look::Ribbon) { k.sqrt() } else { k };
        self.s0 *= s;
        self.s1 *= s;
        if self.ground > NO_GROUND {
            self.ground = foot.y + (self.ground - foot.y) * k;
        }
        match (self.how, self.look) {
            (How::Hug, _) => {
                self.k[0] *= k;
                self.k[1] *= k / slow;
            }
            (How::Halo, _) => {
                self.k[2] *= k;
                self.k[3] *= k;
            }
            (_, Look::Spark) => self.k[0] *= slow,
            (_, Look::Ribbon) => self.k[0] *= s,
            _ => {}
        }
    }
    fn size(&self) -> f32 {
        let u = 1.0 - (self.age / self.life).clamp(0.0, 1.0);
        self.s0 + (self.s1 - self.s0) * (1.0 - u * u * u)
    }
}

const NO_GROUND: f32 = -9999.0;

#[derive(Clone, Copy, Debug)]
struct Boom {
    kind: u8,
    id: u32,
    o: Vec3,
    /// where the ground (or water) is under it
    g: f32,
    t: f32,
    life: f32,
    /// how many times normal size, and how much slower that plays
    scale: f32,
    slow: f32,
    /// may it flash? See `Fx::flash_at`
    flash: bool,
    /// how bright its shells, rings and glows are, less if others just went off
    bright: f32,
    heard: bool,
    hue: f32,
}

impl Boom {
    /// its age as if it had normal size
    fn age(&self) -> f32 {
        self.t / self.slow
    }
}

/// A CLASSIC explosion.
#[derive(Clone, Copy)]
struct Old {
    p: Vec3,
    t: f32,
    size: f32,
    parts: u8,
}

#[derive(Clone, Copy, Debug)]
struct Ring {
    o: Vec3,
    age: f32,
    life: f32,
    r1: f32,
    width: f32,
    col: [f32; 3],
    a: f32,
    add: f32,
    h: [f32; RING_SEG],
    slot: u8,
}

struct Mark {
    mesh: Mesh,
    gpu: Option<StaticMesh>,
    at: Vec3,
    r: f32,
    age: f32,
    /// when it shows, seconds after the first moment
    late: f32,
    /// seconds the glowing layer stays, and its mesh
    glow: Option<(Mesh, f32, Option<StaticMesh>)>,
}

/// What the surroundings are like, set once per frame.
#[derive(Clone, Copy, Debug)]
pub struct Env {
    pub dust: [f32; 3],
    pub wind: Vec3,
    /// others are flying here: nothing may stand in the way for long
    pub mp: bool,
}

impl Default for Env {
    fn default() -> Self {
        Env { dust: [0.52, 0.45, 0.36], wind: Vec3::ZERO, mp: false }
    }
}

/// How the frame is seen and lit.
#[derive(Clone, Copy)]
pub struct View {
    pub pos: Vec3,
    pub fwd: Vec3,
    pub up: Vec3,
    /// half the picture's width and height, one metre from the eye
    pub half: Vec2,
    pub haze: Vec3,
    pub fog: Vec2,
    pub sun: Vec3,
    pub sun_col: Vec3,
    pub night: bool,
}

pub struct Fx {
    pub env: Env,
    classic: Vec<Old>,
    booms: [Option<Boom>; MAX_BOOMS],
    parts: Vec<Part>,
    rings: Vec<Ring>,
    marks: Vec<Mark>,
    order: Vec<(f32, u32)>,
    vs: Vec<Vertex>,
    clock: f32,
    /// particle level and REDUCED FLASHES of the last explosion
    level: u8,
    soft: bool,
    /// share of the largest puffs that is drawn, see FILL
    keep: f32,
    /// what the smoke that is drawn covers, in pictures
    fill: f32,
    /// when the last flashes were, or will be
    flashes: Vec<f32>,
    rng: u32,
    ids: u32,
    last: u8,
    last_classic: bool,
    /// when the last one started, and its size
    recent: (f32, f32),
    /// dev hooks: type, size, particles
    forced: [Option<u8>; 3],
    gfx: Option<Gfx>,
    sounds: Vec<Option<macroquad::audio::Sound>>,
    preview: Option<Box<Preview>>,
}

struct Gfx {
    mat: Material,
    tex: Texture2D,
    /// 0 1 2 0 2 3, 4 5 6 ..
    quads: Vec<u16>,
}

const QUADS: usize = 16000;

fn rnd(s: &mut u32) -> f32 {
    *s ^= *s << 13;
    *s ^= *s >> 17;
    *s ^= *s << 5;
    (*s >> 8) as f32 / 16_777_216.0
}

fn ease(x: f32, p: f32) -> f32 {
    1.0 - (1.0 - x.clamp(0.0, 1.0)).powf(p)
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn hue3(h: f32) -> [f32; 3] {
    let c = hsv(h.rem_euclid(1.0), 0.85, 1.0);
    [c.r, c.g, c.b]
}

/// Colour of the dust a blast lifts: what lies there, but earth rather than
/// the grass on top of it.
pub fn dust(soil: [f32; 3], snow: bool) -> [f32; 3] {
    if snow { [0.90, 0.92, 0.96] } else { mix3(soil, [0.58, 0.48, 0.37], 0.6) }
}

// ---- how each type is built ----

struct Emit<'a> {
    parts: &'a mut Vec<Part>,
    rings: &'a mut Vec<Ring>,
    cap: usize,
    rng: u32,
    /// share of the full particle count, and what that does to the size
    n: f32,
    sz: f32,
    slot: u8,
    o: Vec3,
    g: f32,
    /// the ground is close enough to be hit
    low: bool,
    wet: bool,
    /// how strongly it may flash
    flash: f32,
    env: Env,
    ground: &'a dyn Fn(f32, f32) -> f32,
}

impl Emit<'_> {
    fn n(&self, full: f32) -> usize {
        (full * self.n).ceil() as usize
    }
    fn r(&mut self) -> f32 {
        rnd(&mut self.rng)
    }
    fn rr(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.r()
    }
    fn dir(&mut self) -> Vec3 {
        let y = self.rr(-1.0, 1.0);
        let (s, c) = (self.r() * std::f32::consts::TAU).sin_cos();
        let k = (1.0 - y * y).sqrt();
        Vec3::new(c * k, y, s * k)
    }
    fn dome(&mut self) -> Vec3 {
        let d = self.dir();
        if self.low { Vec3::new(d.x, d.y.abs(), d.z) } else { d }
    }
    fn add(&mut self, mut p: Part) {
        if self.parts.len() < self.cap {
            p.slot = self.slot;
            self.parts.push(p);
        }
    }
    fn puff(&mut self, p: Vec3, life: f32, s0: f32, s1: f32) -> Part {
        let look = Look::Puff((self.r() * 4.0) as u8 % 4);
        let mut q = Part::new(look, p, life, s0 * self.sz, s1 * self.sz);
        q.rot = self.r() * std::f32::consts::TAU;
        q.spin = self.rr(-0.5, 0.5);
        if self.low {
            q.ground = self.g;
        }
        q
    }
    fn dust(&self) -> [f32; 3] {
        if self.wet { [0.80, 0.88, 0.93] } else { self.env.dust }
    }

    /// The first instant: a short glow. Never a white picture: `Fx::draw`
    /// dims it further when it covers a lot of the view.
    fn flash(&mut self, p: Vec3, size: f32, life: f32, col: [f32; 3]) {
        let mut q = Part::new(Look::Glow, p, life, size * 0.55, size).col(col, col);
        q.how = How::Still;
        q.add = 1.0;
        q.a = 0.85 * self.flash;
        q.hold = 0.0;
        self.add(q);
    }

    fn sparks(&mut self, at: Vec3, delay: f32, n: f32, speed: f32, life: f32, c0: [f32; 3], c1: [f32; 3]) {
        for _ in 0..self.n(n) {
            let d = self.dome();
            let l = life * self.rr(0.5, 1.0);
            let mut q = Part::new(Look::Spark, at + d * 0.5, l, 0.13, 0.05).col(c0, c1);
            q.v = d * speed * self.rr(0.45, 1.0) + Vec3::Y * speed * 0.15;
            q.age = -delay;
            (q.grav, q.drag, q.add, q.hold) = (11.0, 0.7, 0.75, 0.5);
            q.k[0] = 0.045;
            q.ground = self.g;
            self.add(q);
        }
    }

    /// Dark lumps with a smoke trail thrown out of the middle.
    fn chunks(&mut self, n: f32, speed: f32, trail: f32, col: [f32; 3], smoke: [f32; 3]) {
        for _ in 0..self.n(n) {
            let d = self.dome();
            let v = Vec3::new(d.x, d.y * 0.8 + 0.55, d.z) * speed * self.rr(0.6, 1.0);
            let s = self.rr(0.25, 0.6);
            let mut q = Part::new(Look::Cube, self.o, 3.2, s, s * 0.6).col(col, col);
            (q.v, q.grav, q.drag) = (v, 18.0, 0.0);
            q.ground = self.g;
            self.add(q);
            let steps = self.n(trail);
            for i in 0..steps {
                let t = 0.10 + 0.95 * i as f32 / steps as f32;
                let p = self.o + v * t - Vec3::Y * 9.0 * t * t;
                if self.low && p.y < self.g {
                    break;
                }
                let l = self.rr(1.5, 2.1);
                let mut q = self.puff(p, l, 0.35, 1.3).col(smoke, smoke);
                (q.age, q.a, q.wind, q.heat, q.cool) = (-t, 0.55, 0.5, 0.75 - t * 0.6, 0.18);
                self.add(q);
            }
        }
    }

    /// Dust or spray racing outwards over the ground.
    fn skirt(&mut self, n: f32, speed: f32, drag: f32, life: f32, s0: f32, s1: f32, a: f32) {
        if !self.low {
            return;
        }
        let c = self.dust();
        let pale = mix3(c, [0.8, 0.78, 0.74], 0.3);
        let n = self.n(n);
        for i in 0..n {
            let th = (i as f32 + self.r()) / n as f32 * std::f32::consts::TAU;
            let l = life * self.rr(0.7, 1.0);
            let o = Vec3::new(self.o.x + th.cos() * 1.5, self.g, self.o.z + th.sin() * 1.5);
            let mut q = self.puff(o, l, s0, s1 * (0.75 + 0.5 * i as f32 / n as f32 % 0.5)).col(c, pale);
            q.v = Vec3::new(th.cos(), 0.0, th.sin()) * speed * self.rr(0.72, 1.0);
            (q.drag, q.how, q.a, q.fade_in, q.hold) = (drag, How::Hug, a, 0.12, 0.2);
            q.k = [self.r() * 0.7 + s0 * 0.35, s1 / life * 0.30, 0.0, 0.0];
            self.add(q);
        }
    }

    fn ring(&mut self, delay: f32, life: f32, r1: f32, width: f32, col: [f32; 3], a: f32, add: f32) {
        if self.low && self.rings.len() < MAX_RINGS {
            let o = Vec3::new(self.o.x, self.g, self.o.z);
            self.rings.push(Ring { o, age: -delay, life, r1, width, col, a, add, h: [self.g; RING_SEG], slot: self.slot });
        }
    }

    /// Smoke with fire inside that cools from the outside in.
    fn fire(&mut self, at: Vec3, delay: f32, n: f32, r: f32, speed: f32, life: f32, cool: f32, smoke: [f32; 3]) {
        for _ in 0..self.n(n) {
            let d = self.dome();
            let k = self.r();
            let l = life * self.rr(0.65, 1.0);
            let end = mix3(smoke, [0.5, 0.49, 0.48], 0.25);
            let big = r * self.rr(0.55, 0.85);
            let mut q = self.puff(at + d * r * 0.25 * k, l, r * 0.30, big).col(smoke, end);
            q.v = d * speed * (0.35 + 0.65 * k) + Vec3::Y * speed * 0.12;
            q.age = -delay;
            (q.drag, q.a, q.fade_in, q.hold) = (3.0, 0.95, 0.03, 0.25);
            q.grav = -self.rr(0.8, 2.6);
            q.heat = self.rr(0.95, 1.25);
            q.cool = cool * (1.25 - 0.6 * k);
            q.wind = 0.6;
            self.add(q);
        }
    }

    /// What ULTRA adds to CLASSIC.
    fn classic_extra(&mut self) {
        self.sparks(self.o, 0.0, 55.0, 17.0, 1.7, [1.0, 0.70, 0.25], [0.95, 0.20, 0.04]);
        self.chunks(5.0, 13.0, 7.0, [0.14, 0.09, 0.07], [0.20, 0.15, 0.13]);
        for _ in 0..self.n(12.0) {
            let d = self.dome();
            let l = self.rr(1.6, 2.4);
            let mut q = self.puff(self.o + d * 5.0, l, 1.2, 3.0).col([0.22, 0.16, 0.14], [0.30, 0.27, 0.25]);
            (q.v, q.drag, q.a, q.age, q.wind, q.hold) = (d * 3.0 + Vec3::Y * 2.0, 1.2, 0.6, -0.6, 0.8, 0.1);
            self.add(q);
        }
    }

    fn mushroom(&mut self, life: f32, thin: f32) {
        self.flash(self.o + Vec3::Y * 2.0, 26.0, 0.35, [1.0, 0.90, 0.72]);
        let smoke = mix3([0.50, 0.42, 0.35], self.env.dust, 0.25);
        let late = [0.72, 0.69, 0.66];
        let n = self.n(130.0);
        for i in 0..n {
            let th = i as f32 * 2.399_963;
            let roll = self.r() * std::f32::consts::TAU;
            // mostly the skin, some inside
            let share = self.r().sqrt();
            let l = life * self.rr(0.72, 1.0);
            let mut q = self.puff(self.o, l, 2.4, 6.2).col(smoke, late);
            (q.how, q.k) = (How::Cap, [th, roll, share, 0.0]);
            (q.a, q.fade_in, q.hold) = (0.95 * thin, 0.05, 0.50);
            q.heat = self.rr(1.05, 1.4);
            q.cool = self.rr(1.8, 3.0) * (1.4 - 0.7 * share);
            q.spin = self.rr(-0.25, 0.25);
            q.ground = NO_GROUND;
            self.add(q);
        }
        let n = self.n(80.0);
        for i in 0..n {
            let th = self.r() * std::f32::consts::TAU;
            let l = life * self.rr(0.66, 0.92);
            let mut q = self.puff(self.o, l, 1.6, 3.4).col(mix3(smoke, self.env.dust, 0.3), late);
            (q.how, q.k) = (How::Stem, [i as f32 / n as f32, th, self.r().sqrt(), 0.0]);
            (q.a, q.fade_in, q.hold) = (0.92 * thin, 0.6, 0.45);
            (q.heat, q.cool) = (self.rr(0.5, 0.95), 1.6);
            self.add(q);
        }
        self.skirt(80.0, 34.0, 1.35, life * 0.55, 2.0, 5.5, 0.75 * thin);
        for (delay, high, r0, r1, a) in [(1.1, 0.62, 5.0, 21.0, 0.34), (2.3, 0.86, 9.0, 25.0, 0.22)] {
            let n = self.n(56.0);
            for i in 0..n {
                let th = i as f32 / n as f32 * std::f32::consts::TAU;
                let mut q = self.puff(self.o, 3.6, 1.5, 2.3).col([0.97; 3], [0.97; 3]);
                (q.how, q.k) = (How::Halo, [th, high, r0, r1]);
                (q.age, q.a, q.fade_in, q.hold, q.ground) = (-delay, a * thin, 0.5, 0.1, NO_GROUND);
                self.add(q);
            }
        }
        self.ring(0.0, 0.7, 30.0, 4.0, [1.0, 0.85, 0.62], 0.55, 0.7);
        self.chunks(9.0, 27.0, 11.0, [0.16, 0.13, 0.11], smoke);
        self.sparks(self.o, 0.0, 70.0, 34.0, 1.8, [1.0, 0.72, 0.30], [0.9, 0.22, 0.04]);
    }

    fn fireball(&mut self, life: f32) {
        let soot = [0.075, 0.068, 0.065];
        self.flash(self.o + Vec3::Y, 11.0, 0.22, [1.0, 0.62, 0.24]);
        let top = self.o + Vec3::Y * 1.0;
        self.fire(top, 0.0, 60.0, 5.4, 19.0, life * 0.62, 0.85, soot);
        // tongues that keep feeding the plume
        for _ in 0..self.n(80.0) {
            let t = self.r();
            let d = self.dir();
            let at = self.o + Vec3::new(d.x * 2.6, 0.8 + self.r() * 2.0, d.z * 2.6);
            let l = life * self.rr(0.45, 0.62);
            let mut q = self.puff(at, l, 1.3, 5.2 - t * 1.6).col(soot, [0.20, 0.19, 0.19]);
            q.v = Vec3::new(-d.x * 1.0, self.rr(7.5, 11.5), -d.z * 1.0);
            q.age = -(0.15 + t * life * 0.38);
            (q.drag, q.wind, q.a, q.fade_in, q.hold) = (0.42, 1.3, 0.93, 0.18, 0.38);
            q.heat = self.rr(0.9, 1.2) * (1.0 - t * 0.25);
            q.cool = 0.62;
            self.add(q);
        }
        // puddles of flame
        if self.low && !self.wet {
            let ground = self.ground;
            for _ in 0..self.n(9.0) {
                let (th, r) = (self.r() * std::f32::consts::TAU, self.rr(3.0, 9.5));
                let (x, z) = (self.o.x + th.cos() * r, self.o.z + th.sin() * r);
                let y = ground(x, z);
                for i in 0..9 {
                    let at = Vec3::new(x + self.rr(-0.8, 0.8), y + 0.1, z + self.rr(-0.8, 0.8));
                    let l = self.rr(0.6, 1.0);
                    let mut q = self.puff(at, l, 1.15, 0.35).col(soot, soot);
                    q.v = Vec3::new(self.rr(-0.3, 0.3), self.rr(2.0, 3.4), self.rr(-0.3, 0.3));
                    q.age = -(0.25 + i as f32 * 0.40 + self.r() * 0.4);
                    (q.heat, q.cool, q.add, q.fade_in, q.ground, q.wind) = (1.0, 0.7, 0.4, 0.15, y, 0.4);
                    self.add(q);
                }
            }
        }
        self.sparks(self.o, 0.0, 60.0, 19.0, 2.0, [1.0, 0.66, 0.2], [0.8, 0.15, 0.02]);
        self.chunks(5.0, 15.0, 8.0, [0.07; 3], soot);
        self.ring(0.0, 0.5, 13.0, 3.0, [1.0, 0.5, 0.15], 0.5, 0.8);
    }

    fn shockwave(&mut self) {
        // a thin line of light, then the air itself
        let c = self.o + Vec3::Y * 1.2;
        let mut q = Part::new(Look::Streak, c, 0.30, 8.0, 34.0).col([0.86, 0.95, 1.0], [0.55, 0.78, 1.0]);
        (q.how, q.add, q.a, q.hold, q.k[0]) = (How::Still, 0.9, 0.95 * self.flash, 0.1, 0.045);
        self.add(q);
        self.flash(c, 7.0, 0.16, [0.80, 0.92, 1.0]);
        for (delay, life, r, a) in [(0.0, 0.62, 34.0, 0.85), (0.09, 0.85, 26.0, 0.40)] {
            let mut q = Part::new(Look::Shell, c, life, 1.0, r).col([0.94, 0.98, 1.0], [0.78, 0.88, 0.97]);
            (q.how, q.add, q.a, q.hold, q.age) = (How::Still, 0.35, a, 0.15, -delay);
            self.add(q);
        }
        self.ring(0.0, 0.75, 34.0, 3.4, [0.95, 0.98, 1.0], 0.85, 0.35);
        self.ring(0.12, 1.0, 27.0, 1.8, [0.95, 0.98, 1.0], 0.55, 0.35);
        // a low wall of dust runs behind the front, nothing stays in the middle
        self.skirt(110.0, 62.0, 2.3, 2.6, 0.9, 3.3, 0.62);
        self.skirt(50.0, 34.0, 2.0, 2.0, 0.7, 2.4, 0.42);
        let n = self.n(26.0);
        for i in 0..n {
            let th = i as f32 / n as f32 * std::f32::consts::TAU;
            let out = Vec3::new(th.cos(), 0.0, th.sin());
            let mut q = self.puff(c + out * 1.2, 1.1, 0.8, 2.2).col([0.86, 0.88, 0.90], [0.93; 3]);
            (q.v, q.drag, q.a, q.hold, q.ground) = (out * 13.0, 2.6, 0.34, 0.05, NO_GROUND);
            self.add(q);
        }
        if self.low {
            let c = mix3(self.dust(), [0.2; 3], 0.4);
            for _ in 0..self.n(60.0) {
                let d = self.dome();
                let s = self.rr(0.10, 0.28);
                let mut q = Part::new(Look::Cube, Vec3::new(self.o.x, self.g + 0.3, self.o.z), 1.8, s, s).col(c, c);
                q.v = Vec3::new(d.x, 0.10 + 0.22 * d.y, d.z) * self.rr(18.0, 42.0);
                (q.grav, q.drag, q.ground) = (16.0, 0.8, self.g);
                self.add(q);
            }
        }
    }

    fn cluster(&mut self) {
        let smoke = mix3([0.52, 0.49, 0.46], self.env.dust, 0.3);
        self.flash(self.o + Vec3::Y, 8.0, 0.16, [1.0, 0.82, 0.5]);
        self.fire(self.o + Vec3::Y, 0.0, 26.0, 3.6, 13.0, 1.9, 0.28, smoke);
        self.sparks(self.o, 0.0, 40.0, 22.0, 0.9, [1.0, 0.85, 0.5], [1.0, 0.3, 0.05]);
        self.ring(0.0, 0.4, 9.0, 1.6, [1.0, 0.8, 0.5], 0.5, 0.6);
        let ground = self.ground;
        for i in 0..14 {
            let th = i as f32 * 2.399_963 + self.r() * 0.5;
            let r = 7.0 + 13.0 * (i as f32 / 13.0).sqrt() * self.rr(0.9, 1.1);
            let t = 0.45 + i as f32 * 0.115 + self.r() * 0.08;
            let (x, z) = (self.o.x + th.cos() * r, self.o.z + th.sin() * r);
            let y = if self.low { ground(x, z) } else { self.o.y + self.rr(-4.0, 6.0) };
            let to = Vec3::new(x, y, z);
            let v = (to - self.o) / t + Vec3::Y * 9.0 * t;
            // the bright dot on its way out, and its trail
            let mut q = Part::new(Look::Spark, self.o, t, 0.42, 0.34).col([1.0, 0.9, 0.6], [1.0, 0.55, 0.2]);
            (q.v, q.grav, q.add, q.hold, q.k[0]) = (v, 18.0, 0.6, 1.0, 0.04);
            self.add(q);
            let steps = self.n(15.0);
            for j in 0..steps {
                let tt = t * (j as f32 + 0.5) / steps as f32;
                let mut q = self.puff(self.o + v * tt - Vec3::Y * 9.0 * tt * tt, 1.5, 0.22, 0.85).col([0.78; 3], [0.85; 3]);
                (q.age, q.a, q.wind, q.hold) = (-tt, 0.36, 0.5, 0.05);
                self.add(q);
            }
            let g = self.g;
            self.g = y;
            self.fire(to + Vec3::Y * 0.8, t, 9.0, 3.3, 12.0, 1.9, 0.32, smoke);
            self.sparks(to + Vec3::Y * 0.4, t, 10.0, 16.0, 0.8, [1.0, 0.85, 0.5], [1.0, 0.35, 0.08]);
            // a pencil of earth
            for _ in 0..if self.low { self.n(4.0) } else { 0 } {
                let c = self.dust();
                let mut q = self.puff(to, 1.2, 0.35, 1.25).col(c, c);
                q.v = Vec3::new(self.rr(-1.4, 1.4), self.rr(6.0, 11.0), self.rr(-1.4, 1.4));
                (q.age, q.grav, q.drag, q.a, q.hold) = (-t, 9.0, 0.8, 0.75, 0.15);
                self.add(q);
            }
            self.g = g;
        }
    }

    /// One shell of stars. `up`: only the upper half.
    fn stars(&mut self, at: Vec3, t: f32, n: f32, speed: f32, a: [f32; 3], b: [f32; 3], up: bool, flash: f32) {
        let mut q = Part::new(Look::Glow, at, 0.35, speed * 0.16, speed * 0.30).col(mix3(a, [1.0; 3], 0.4), a);
        (q.how, q.add, q.a, q.hold, q.age) = (How::Still, 0.9, 0.75 * flash, 0.0, -t);
        self.add(q);
        let n = self.n(n);
        for i in 0..n {
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
            let y = if up { y.abs() * 0.95 + 0.05 } else { y };
            let (s, c) = (i as f32 * 2.399_963).sin_cos();
            let k = (1.0 - y * y).sqrt();
            let d = Vec3::new(c * k, y, s * k);
            // two of three follow a leader and draw its tail
            let tail = i % 3;
            let l = self.rr(1.7, 2.3) - tail as f32 * 0.25;
            let mut q = Part::new(Look::Spark, at, l, 0.40 - 0.07 * tail as f32, 0.17);
            q = q.col(mix3(a, [1.0; 3], 0.25), if i % 2 == 0 { b } else { a });
            q.v = d * speed * (1.0 - 0.16 * tail as f32) * self.rr(0.96, 1.04);
            (q.age, q.grav, q.drag, q.add, q.hold) = (-t, 4.2, 1.45, 0.25, 0.55);
            q.k = [0.10 + 0.05 * tail as f32, 1.0, 0.0, 0.0];
            self.add(q);
        }
        for _ in 0..self.n(7.0) {
            let d = self.dir();
            let mut q = self.puff(at + d * 1.5, 2.6, 1.5, 4.2).col([0.62; 3], [0.7; 3]);
            (q.v, q.drag, q.a, q.hold, q.age, q.wind) = (d * 3.0, 1.5, 0.20, 0.1, -t, 1.0);
            self.add(q);
        }
    }

    fn fireworks(&mut self, hue: f32, flash: [f32; 4]) {
        self.stars(self.o + Vec3::Y * 0.8, 0.0, 200.0, 32.0, hue3(hue), hue3(hue + 0.12), self.low, flash[0]);
        self.sparks(self.o, 0.0, 40.0, 13.0, 1.6, [1.0, 0.9, 0.55], [1.0, 0.6, 0.15]);
        for i in 0..3 {
            let t = 0.85 + i as f32 * 0.62;
            let th = hue * 6.0 + i as f32 * 2.2;
            let to = self.o + Vec3::new(th.cos() * 10.0, 17.0 + i as f32 * 5.0, th.sin() * 10.0);
            let v = (to - self.o) / t + Vec3::Y * 4.5 * t;
            let mut q = Part::new(Look::Spark, self.o, t, 0.34, 0.24).col([1.0, 0.92, 0.7], [1.0, 0.8, 0.4]);
            (q.v, q.grav, q.add, q.hold, q.k[0]) = (v, 9.0, 0.5, 1.0, 0.07);
            self.add(q);
            let steps = self.n(16.0);
            for j in 0..steps {
                let tt = t * (j as f32 + 0.5) / steps as f32;
                let at = self.o + v * tt - Vec3::Y * 4.5 * tt * tt;
                let mut q = Part::new(Look::Spark, at, 0.7, 0.18, 0.06).col([1.0, 0.85, 0.5], [1.0, 0.5, 0.15]);
                q.v = Vec3::new(self.rr(-0.8, 0.8), self.rr(-2.5, -0.5), self.rr(-0.8, 0.8));
                (q.age, q.grav, q.add, q.hold, q.k[0]) = (-tt, 3.0, 0.5, 0.3, 0.05);
                self.add(q);
            }
            let h = hue + 0.27 * (i + 1) as f32;
            self.stars(to, t, 150.0, 25.0 + i as f32 * 2.5, hue3(h), hue3(h + 0.14 * (i as f32 - 1.0)), false, flash[i + 1]);
        }
    }

    fn plasma(&mut self) {
        let (cy, vi) = ([0.20, 0.88, 1.0], [0.58, 0.26, 1.0]);
        let c = self.o + Vec3::Y * 1.6;
        // drawn in first, then let go
        for _ in 0..self.n(40.0) {
            let d = self.dir();
            let r = self.rr(5.0, 9.0);
            let mut q = Part::new(Look::Spark, c + d * r, 0.15, 0.10, 0.05).col(vi, cy);
            (q.v, q.add, q.hold, q.k[0]) = (-d * r / 0.16, 0.6, 1.0, 0.05);
            self.add(q);
        }
        self.flash(c, 9.0, 0.40, [0.45, 0.85, 1.0]);
        for (delay, life, r, col, a) in [(0.10, 1.25, 13.0, cy, 0.95), (0.20, 1.45, 10.0, vi, 0.90), (0.34, 1.5, 6.5, cy, 0.6)] {
            let mut q = Part::new(Look::Shell, c, life, 0.6, r).col(col, vi);
            (q.how, q.add, q.a, q.hold, q.age) = (How::Still, 0.45, a, 0.35, -delay);
            self.add(q);
        }
        for i in 0..self.n(70.0) {
            let d = self.dome();
            let col = if i % 3 == 0 { vi } else { cy };
            let l = self.rr(1.0, 2.2);
            let mut q = self.puff(c + d, l, 0.9, 2.8).col(col, vi);
            q.v = d * self.rr(4.0, 17.0);
            (q.age, q.drag, q.add, q.a, q.lit, q.hold) = (-0.10, 2.4, 0.45, 0.26, false, 0.15);
            self.add(q);
        }
        for i in 0..self.n(70.0) {
            let d = self.dome();
            let mut q = Part::new(Look::Spark, c, self.rr(0.8, 2.2), 0.13, 0.05);
            q = q.col([0.75, 0.97, 1.0], if i % 2 == 0 { cy } else { vi });
            q.v = d * self.rr(8.0, 24.0);
            (q.age, q.drag, q.grav, q.add, q.hold, q.k[0]) = (-0.10, 1.9, -0.6, 0.5, 0.5, 0.05);
            self.add(q);
        }
        self.ring(0.10, 0.8, 22.0, 1.5, cy, 0.95, 0.5);
        self.ring(0.28, 1.0, 16.0, 1.1, vi, 0.9, 0.5);
    }

    fn confetti(&mut self, hue: f32) {
        // the pop: a white puff with a little coloured powder, gone at once
        for i in 0..self.n(26.0) {
            let d = self.dome();
            let c = if i % 2 == 0 { [0.95; 3] } else { mix3(hue3(hue + (i % 5) as f32 * 0.2), [1.0; 3], 0.25) };
            let l = self.rr(0.7, 1.5);
            let mut q = self.puff(self.o + d * 0.5, l, 0.7, 2.5).col(c, mix3(c, [1.0; 3], 0.4));
            q.v = d * self.rr(5.0, 13.0) + Vec3::Y * 4.0;
            (q.drag, q.a, q.hold, q.wind) = (3.0, 0.75, 0.05, 0.8);
            self.add(q);
        }
        // paper shoots up, runs out of speed and takes its time coming down
        for i in 0..self.n(520.0) {
            let d = self.dome();
            let c = match i % 11 {
                0 | 1 => [1.0, 0.80, 0.25],
                2 => [0.96; 3],
                _ => hue3(self.r()),
            };
            let s = self.rr(0.20, 0.36);
            let mut q = Part::new(Look::Flake, self.o, self.rr(10.0, 16.5), s, s).col(c, c);
            q.v = Vec3::new(d.x * 0.85, d.y.abs() * 0.8 + 0.5, d.z * 0.85) * self.rr(10.0, 38.0);
            (q.drag, q.grav, q.wind, q.hold) = (1.6, self.rr(2.6, 4.4), 1.0, 0.82);
            q.rot = self.r() * 6.28;
            q.spin = self.rr(3.0, 9.0);
            q.k = [self.rr(1.0, 1.9), self.r() * 6.28, 0.0, 0.0];
            q.ground = self.g;
            self.add(q);
        }
        for i in 0..self.n(20.0) {
            let d = self.dome();
            let c = hue3(hue + i as f32 * 0.17);
            let mut q = Part::new(Look::Ribbon, self.o, self.rr(9.0, 15.0), 0.10, 0.10).col(c, c);
            q.v = Vec3::new(d.x, d.y.abs() * 0.7 + 0.8, d.z) * self.rr(14.0, 26.0);
            (q.drag, q.grav, q.wind, q.hold) = (1.5, 3.4, 1.0, 0.82);
            q.k = [self.rr(1.8, 3.2), self.r() * 6.28, 0.0, 0.0];
            q.ground = self.g;
            self.add(q);
        }
    }

    fn blocky(&mut self) {
        let grid = |v: Vec3| (v * 2.0).round() * 0.5;
        let o = grid(self.o + Vec3::Y);
        let mut q = Part::new(Look::Cube, o, 0.16, 3.0, 6.5).col([1.0, 0.95, 0.72], [1.0, 0.85, 0.45]);
        (q.how, q.lit, q.add, q.a) = (How::Still, false, 0.25, (0.35 + 0.6 * self.flash).min(0.95));
        self.add(q);
        for _ in 0..self.n(90.0) {
            let d = self.dome();
            let k = self.r();
            let mut q = Part::new(Look::Cube, o + d * 1.2, self.rr(1.2, 3.0), 1.1, 2.6 - k).col([0.52, 0.50, 0.49], [0.34; 3]);
            q.v = d * 15.0 * (0.25 + 0.75 * k);
            (q.drag, q.grav, q.heat, q.cool, q.age) = (3.2, -2.6, 1.2, 0.65, -0.05 * self.r());
            // snapped to a grid when drawn
            q.k[1] = 1.0;
            self.add(q);
        }
        for i in 0..self.n(75.0) {
            let d = self.dome();
            let s = self.rr(0.28, 0.6);
            let c = [self.dust(), mix3(self.dust(), [0.12; 3], 0.45), [0.45; 3]][i % 3];
            let mut q = Part::new(Look::Cube, o, self.rr(1.6, 3.0), s, s).col(c, c);
            q.v = Vec3::new(d.x, d.y + 0.5, d.z) * self.rr(7.0, 17.0);
            (q.grav, q.ground) = (20.0, self.g);
            self.add(q);
        }
        if self.low {
            // a square wave
            let n = (self.n(44.0) / 4).max(3);
            for side in 0..4 {
                for i in 0..n {
                    let u = (i as f32 + 0.5) / n as f32 * 2.0 - 1.0;
                    let (x, z) = [(1.0, u), (-1.0, -u), (u, 1.0), (-u, -1.0)][side];
                    let mut q = Part::new(Look::Cube, Vec3::new(o.x, self.g, o.z), 0.95, 1.0, 0.35);
                    q = q.col(mix3(self.dust(), [1.0; 3], 0.45), self.dust());
                    q.v = Vec3::new(x, 0.0, z) * 30.0;
                    (q.drag, q.how, q.k) = (2.4, How::Hug, [0.4, 0.0, 0.0, 0.0]);
                    self.add(q);
                }
            }
        }
    }
}

// ---- the mushroom's outline ----

/// Height and the two radii of the rolling cap `t` seconds in, for scale 1.
fn cap(t: f32) -> (f32, f32, f32) {
    let k = ease(t / 7.5, 2.3);
    (3.0 + 35.0 * k + 0.25 * t, 2.2 + 8.6 * ease(t / 7.0, 2.0), 3.0 + 4.4 * ease(t / 6.0, 2.0))
}

/// Colour, strength and reach of the light an explosion throws around it.
fn light(b: &Boom, soft: bool) -> ([f32; 3], f32, f32) {
    let t = b.age();
    let fall = |k: f32| (-t / k).exp();
    let (col, k, reach) = match b.kind {
        MUSHROOM => ([1.0, 0.58, 0.26], 1.6 * fall(0.25) + 1.5 * (-t / 2.6).exp(), 75.0),
        FIREBALL => ([1.0, 0.45, 0.12], 0.9 * fall(0.3) + 1.3 * (1.0 - smooth(0.8, 4.0, t)), 38.0),
        SHOCKWAVE => ([0.75, 0.88, 1.0], 1.5 * fall(0.09), 45.0),
        CLUSTER => ([1.0, 0.66, 0.30], 1.2 * fall(0.18) + 0.75 * smooth(0.3, 0.6, t) * (1.0 - smooth(1.7, 2.4, t)), 30.0),
        FIREWORKS => (hue3(b.hue + 0.27 * (t / 0.8).floor().min(3.0)), 0.9 * (1.0 - smooth(1.8, 4.2, t)), 48.0),
        PLASMA => ([0.30, 0.75, 1.0], 1.5 * smooth(0.0, 0.12, t) * (1.0 - smooth(0.5, 1.9, t)), 36.0),
        BLOCKY => ([1.0, 0.64, 0.25], 1.5 * (1.0 - ((t * 6.0).floor() / 6.0 / 1.2).min(1.0)), 30.0),
        _ => ([0.0; 3], 0.0, 1.0),
    };
    // without a flash the light only swells
    let k = if soft || !b.flash { k.min(0.8) * smooth(0.0, 0.45, t) } else { k };
    (col, if soft { k * 0.5 } else { k }, reach * b.scale)
}

impl Fx {
    /// Without pictures and sound; `load` adds them.
    pub fn new() -> Fx {
        Fx {
            classic: Vec::new(),
            env: Env::default(),
            booms: [None; MAX_BOOMS],
            parts: Vec::with_capacity(CAPS[3] + SPARE),
            rings: Vec::with_capacity(MAX_RINGS),
            marks: Vec::with_capacity(MAX_MARKS + 1),
            order: Vec::with_capacity(CAPS[3] + SPARE),
            vs: Vec::new(),
            clock: 0.0,
            level: HIGH,
            soft: false,
            keep: 1.0,
            fill: 0.0,
            flashes: Vec::with_capacity(16),
            rng: 0x9E37_79B9,
            ids: 0,
            last: RANDOM,
            last_classic: false,
            recent: (-99.0, 1.0),
            forced: [None; 3],
            gfx: None,
            sounds: Vec::new(),
            preview: None,
        }
    }

    pub async fn load() -> Fx {
        let mut fx = Fx::new();
        fx.rng ^= (macroquad::miniquad::date::now() * 1000.0) as u32 | 1;
        // dev hooks: they replace the choice from the menu
        fx.forced = ["TRYP_BOOM", "TRYP_BOOM_SIZE", "TRYP_BOOM_PARTS"]
            .map(|n| std::env::var(n).ok().and_then(|v| v.split(',').next()?.trim().parse().ok()));
        fx.gfx = Gfx::new();
        for k in 0..KINDS as u8 {
            fx.sounds.push(match k {
                // its sound is the crash itself, as it always was
                CLASSIC => None,
                _ => macroquad::audio::load_sound_from_bytes(&sound(k)).await.ok(),
            });
        }
        fx
    }

    /// What this pilot's next explosion looks like: a concrete type, so that
    /// it can also be told to others.
    pub fn choice(&mut self) -> Style {
        self.pick(prefs())
    }

    fn pick(&mut self, prefs: Prefs) -> Style {
        let size = self.forced[1].unwrap_or(prefs.size);
        let kind = match self.forced[0].unwrap_or(prefs.kind) {
            RANDOM => {
                // never the same twice in a row
                let mut k = (rnd(&mut self.rng) * KINDS as f32) as u8 % KINDS as u8;
                if k == self.last {
                    k = (k + 1) % KINDS as u8;
                }
                self.last = k;
                k
            }
            k => k,
        };
        Style { kind, size }.known()
    }

    /// How many times normal size a style is drawn here.
    pub fn drawn_size(&self, style: Style) -> f32 {
        let s = SIZES[style.known().size as usize];
        if self.env.mp { s.min(MP_SIZE) } else { s }
    }

    /// At most three flashes in any second, whatever goes off: a denied one
    /// swells instead. Explosions of the same moment flash as one.
    fn flash_at(&mut self, t: f32) -> bool {
        self.flashes.retain(|f| *f > self.clock - 2.0);
        if self.flashes.iter().any(|f| (f - t).abs() < 0.05) {
            return true;
        }
        let ok = self.flashes.iter().filter(|f| (*f - t).abs() < 1.05).count() < 3;
        if ok {
            self.flashes.push(t);
        }
        ok
    }

    /// Somebody was shot down in a dogfight: on top of the usual burst the
    /// type chosen here, always small. CLASSIC adds nothing.
    pub fn wreck(&mut self, at: Vec3, ground: &dyn Fn(f32, f32) -> f32) {
        let kind = self.choice().kind;
        if kind != CLASSIC {
            self.start(Style { kind, size: 0 }, at, false, ground, prefs());
        }
    }

    /// Set off an explosion. `ground` gives the height of the ground or the
    /// water, `wet` says which of them is under it.
    pub fn start(&mut self, style: Style, at: Vec3, wet: bool, ground: &dyn Fn(f32, f32) -> f32, prefs: Prefs) {
        let Style { kind, .. } = style.known();
        let size = self.drawn_size(style);
        let level = self.forced[2].unwrap_or(prefs.parts).min(3);
        let mp = self.env.mp;
        self.level = level;
        self.soft = prefs.soft;
        self.ids += 1;
        self.recent = (self.clock, size);
        self.last_classic = kind == CLASSIC;
        if kind == CLASSIC {
            self.classic.push(Old { p: at, t: 0.0, size, parts: level });
            if level <= HIGH {
                return;
            }
        }
        if self.booms.iter().all(Option::is_some) {
            let old = (0..MAX_BOOMS).min_by_key(|&i| self.booms[i].unwrap().id).unwrap();
            self.drop_slot(old);
        }
        let slot = self.booms.iter().position(Option::is_none).unwrap();
        // several at once share the budget
        let active = self.booms.iter().flatten().count();
        let n = COUNT_K[level as usize] / (1.0 + 0.10 * active as f32);
        // waves of light that sweep past one after the other would flicker
        let fresh = self.booms.iter().flatten().filter(|b| b.t < 1.5).count();
        let bright = if prefs.soft { 0.4 } else { 1.0 } / (1.0 + 0.9 * fresh as f32);
        // the mushroom is a landmark; among others it is a small, quick one
        let (scale, slow) = if kind == MUSHROOM && mp { (0.55 * size, 0.5) } else { (size, size.powf(0.3)) };
        let g = ground(at.x, at.z);
        let low = at.y - g < 9.0;
        // a mushroom stands on the ground under it
        let o = if low { at.with_y(at.y.max(g + 0.4)) } else { at };
        // everything is laid out at normal size around this point, then grown
        let foot = if low { at.with_y(g) } else { at };
        let near = |x: f32, z: f32| foot.y + (ground(foot.x + (x - foot.x) * scale, foot.z + (z - foot.z) * scale) - foot.y) / scale;
        let mut flash = |t: f32| if self.flash_at(self.clock + t * slow) && !prefs.soft { 1.0 } else { 0.0 };
        let mut flashes = [if kind == CLASSIC { 0.0 } else { flash(0.0) }; 4];
        if kind == FIREWORKS {
            for (i, f) in flashes.iter_mut().enumerate().skip(1) {
                *f = flash(0.85 + (i - 1) as f32 * 0.62);
            }
        }
        let hue = rnd(&mut self.rng);
        let first = self.parts.len();
        let first_ring = self.rings.len();
        let mut e = Emit {
            parts: &mut self.parts,
            rings: &mut self.rings,
            cap: CAPS[3] + SPARE,
            rng: self.rng | 1,
            n,
            sz: SIZE_K[level as usize],
            slot: slot as u8,
            o,
            g,
            low,
            wet,
            flash: flashes[0],
            env: Env { dust: voxel::soil(at).unwrap_or(self.env.dust), ..self.env },
            ground: &near,
        };
        match kind {
            CLASSIC => e.classic_extra(),
            MUSHROOM => e.mushroom(15.0, if mp { 0.65 } else { 1.0 }),
            FIREBALL => e.fireball(if mp { 4.4 } else { 6.6 }),
            SHOCKWAVE => e.shockwave(),
            CLUSTER => e.cluster(),
            FIREWORKS => e.fireworks(hue, flashes),
            PLASMA => e.plasma(),
            CONFETTI => e.confetti(hue),
            _ => e.blocky(),
        }
        self.rng = e.rng;
        for p in &mut self.parts[first..] {
            p.grow(foot, scale, slow);
        }
        for r in &mut self.rings[first_ring..] {
            r.r1 *= scale;
            r.width *= scale;
            r.age *= slow;
            r.life *= slow;
        }
        // until its last particle is gone
        let life = self.parts[first..].iter().map(|p| p.life - p.age).fold(0.0, f32::max);
        let o = foot + (o - foot) * scale;
        self.booms[slot] = Some(Boom { kind, id: self.ids, o, g, t: 0.0, life, scale, slow, flash: flashes[0] > 0.0, bright, heard: false, hue });
        self.thin(first, CAPS[level as usize]);
    }

    /// Make room for the newest explosion: the ones before it lose every
    /// so-many-th particle, and the rest grow a little to close the gaps.
    fn thin(&mut self, old: usize, cap: usize) {
        let over = self.parts.len().saturating_sub(cap);
        if over == 0 {
            return;
        }
        let keep = old.saturating_sub(over) as f32 / old.max(1) as f32;
        let grow = keep.max(0.2).powf(-0.3);
        let (mut i, mut sum) = (0, 0.0);
        self.parts.retain_mut(|p| {
            i += 1;
            if i > old {
                return true;
            }
            sum += keep;
            if sum < 1.0 {
                return false;
            }
            sum -= 1.0;
            if matches!(p.look, Look::Puff(_)) {
                p.s0 *= grow;
                p.s1 *= grow;
            }
            true
        });
        self.parts.truncate(cap);
    }

    fn drop_slot(&mut self, i: usize) {
        self.booms[i] = None;
        self.parts.retain(|p| p.slot as usize != i);
        self.rings.retain(|r| r.slot as usize != i);
    }

    /// Take back the explosion started last, but not the traces it left.
    pub fn undo(&mut self) {
        if self.last_classic {
            self.classic.pop();
        }
        if let Some(i) = (0..MAX_BOOMS).find(|&i| self.booms[i].is_some_and(|b| b.id == self.ids)) {
            self.drop_slot(i);
        }
    }

    pub fn clear(&mut self) {
        self.classic.clear();
        self.booms = [None; MAX_BOOMS];
        self.parts.clear();
        self.rings.clear();
        self.marks.clear();
    }

    /// The rubble that main.rs just threw, in the colours of the type.
    pub fn dress(&mut self, style: Style, debris: &mut [(Vec3, Vec3, Vec3, Color, f32)], fresh: f32) {
        let kind = style.known().kind;
        if matches!(kind, CLASSIC | MUSHROOM | CLUSTER) {
            return;
        }
        for d in debris.iter_mut().filter(|d| d.4 == fresh) {
            let c = d.3;
            let glowing = c.r > 0.65 && c.b < 0.15;
            let k = rnd(&mut self.rng);
            d.3 = match kind {
                FIREBALL => Color::new(c.r * 0.35, c.g * 0.30, c.b * 0.28, 1.0),
                PLASMA if glowing => Color::new(0.25, 0.85, 1.0, 1.0),
                PLASMA => Color::new(c.r * 0.55, c.g * 0.65, c.b * 0.7 + 0.25, 1.0),
                CONFETTI | FIREWORKS if glowing || kind == CONFETTI => {
                    let h = hue3(k);
                    Color::new(h[0], h[1], h[2], 1.0)
                }
                SHOCKWAVE if glowing => Color::new(0.55, 0.54, 0.52, 1.0),
                _ => c,
            };
            if kind == CONFETTI {
                d.2 *= Vec3::new(1.0, 0.25, 0.7);
            }
        }
    }

    pub fn step(&mut self, dt: f32, ground: &dyn Fn(f32, f32) -> f32) {
        self.clock += dt;
        for e in self.classic.iter_mut() {
            e.t += dt;
        }
        self.classic.retain(|e| e.t < KAMIKAZE_FX_DUR);
        for b in self.booms.iter_mut().flatten() {
            b.t += dt;
        }
        for r in self.rings.iter_mut() {
            r.age += dt;
            let rad = r.radius() - r.width * 0.5;
            for (i, h) in r.h.iter_mut().enumerate().filter(|_| r.age > 0.0) {
                let (s, c) = (i as f32 / RING_SEG as f32 * std::f32::consts::TAU).sin_cos();
                // a cliff does not lift the ring into the sky
                *h = ground(r.o.x + c * rad, r.o.z + s * rad).clamp(r.o.y - 6.0, r.o.y + 6.0);
            }
        }
        self.rings.retain(|r| r.age < r.life);
        for m in self.marks.iter_mut() {
            m.age += dt;
        }
        self.marks.retain(|m| m.age < MARK_LIFE);
        let mut i = 0;
        while i < self.parts.len() {
            let p = &mut self.parts[i];
            p.age += dt;
            if p.age >= p.life {
                self.parts.swap_remove(i);
                continue;
            }
            i += 1;
            if p.age < 0.0 {
                continue;
            }
            p.rot += p.spin * dt;
            let Some(b) = &self.booms[p.slot as usize] else { continue };
            // high up the wind has pushed a cloud further
            let t = b.age();
            let lean = |y: f32| self.env.wind.clamp_length_max(4.0) * (y / 40.0) * b.t * (t / 8.0).min(1.0) * 0.6;
            match p.how {
                How::Still => {}
                How::Fly | How::Hug => {
                    let slow = (-p.drag * dt).exp();
                    p.v *= slow;
                    p.v.y -= p.grav * dt;
                    p.p += (p.v + self.env.wind * p.wind) * dt;
                    if p.how == How::Hug {
                        let g = ground(p.p.x, p.p.z);
                        // a wall stops it
                        if g > p.ground + 3.0 && p.ground > NO_GROUND {
                            p.p -= p.v * dt;
                            p.v = Vec3::ZERO;
                        } else {
                            p.ground = g;
                        }
                        p.p.y = p.ground.max(b.g - 30.0) + p.k[0] + p.k[1] * p.age;
                    } else if matches!(p.look, Look::Cube | Look::Spark | Look::Flake | Look::Ribbon) && p.v.y < 0.0 && p.grav > 0.0 {
                        let paper = matches!(p.look, Look::Flake | Look::Ribbon);
                        if paper {
                            let t = p.age * 2.2 + p.k[1];
                            p.p += Vec3::new(t.sin(), 0.0, (t * 1.3).cos()) * dt * 1.5;
                        }
                        if p.p.y < b.g + 25.0 {
                            let g = ground(p.p.x, p.p.z) + if p.look == Look::Cube { p.s1 * 0.5 } else { 0.08 };
                            if p.p.y < g {
                                p.p.y = g;
                                let up = if paper { 0.0 } else { 0.32 };
                                p.v = Vec3::new(p.v.x * 0.55, -p.v.y * up, p.v.z * 0.55);
                                if paper {
                                    // it lies there until it fades
                                    p.v = Vec3::ZERO;
                                    (p.spin, p.wind, p.grav, p.rot) = (0.0, 0.0, 0.0, 0.05);
                                }
                            }
                        }
                    }
                }
                How::Cap => {
                    let (h, r1, r2) = cap(b.age());
                    // up through the middle, over the top and down outside
                    let roll = p.k[1] - 1.9 * ease(t / 9.0, 1.6) * 3.4;
                    let r = r1 + r2 * p.k[2] * roll.cos();
                    let (s, c) = (p.k[0] + t * 0.03).sin_cos();
                    let y = h + r2 * 0.80 * p.k[2] * roll.sin();
                    p.p = b.o + Vec3::new(c * r, y, s * r) * b.scale + lean(y);
                }
                How::Stem => {
                    let (h, ..) = cap(b.age());
                    let f = (p.k[0] + t * 0.05).fract();
                    let r = (1.7 + 0.9 * ease(t / 6.0, 1.5)) * (1.0 + 1.8 * (1.0 - f).powi(5) + 0.9 * f.powi(5));
                    let (s, c) = (p.k[1] + t * 0.25 + f * 2.0).sin_cos();
                    let y = f * h;
                    p.p = b.o + Vec3::new(c * r * p.k[2], y, s * r * p.k[2]) * b.scale + lean(y);
                    p.k[3] = smooth(0.0, 0.05, f) * smooth(1.0, 0.92, f);
                }
                How::Halo => {
                    let u = ease(p.age / p.life, 2.0);
                    let r = p.k[2] + (p.k[3] - p.k[2]) * u;
                    let (s, c) = p.k[0].sin_cos();
                    let y = cap(b.age()).0 * p.k[1];
                    p.p = b.o + Vec3::new(c * r, y * b.scale, s * r) + lean(y);
                }
            }
        }
        for i in 0..MAX_BOOMS {
            if self.booms[i].is_some_and(|b| b.t > b.life) {
                self.drop_slot(i);
            }
        }
    }

    /// How much an explosion shakes a camera there, for main.rs's `shake`.
    pub fn shake(&self, cam: Vec3) -> f32 {
        let one = |b: &Boom| {
            let t = b.age();
            let k = match b.kind {
                MUSHROOM => 0.55 * (-t / 0.35).exp() + 0.26 * (-t / 2.2).exp(),
                FIREBALL => 0.30 * (-t / 0.8).exp(),
                // one hard kick when the front passes
                SHOCKWAVE => 0.9 * (1.0 - ((t - cam.distance(b.o) / 60.0) / 0.12).abs()).max(0.0),
                CLUSTER if t < 2.1 => 0.20 * (t * 7.3).sin().abs().powi(3),
                FIREWORKS => 0.15 * (-t / 0.2).exp(),
                PLASMA => 0.22 * (1.0 - smooth(0.2, 1.1, t)),
                BLOCKY => 0.45 * (1.0 - (t * 8.0).floor() / 4.0).max(0.0),
                _ => 0.0,
            };
            let near = (1.0 - cam.distance(b.o) / (170.0 * b.scale.max(0.5))).max(0.0);
            k * near * near * b.scale.powf(0.6)
        };
        self.booms.iter().flatten().map(one).fold(0.0, f32::max)
    }

    /// The kick and the crash sound main.rs gives every explosion follow the
    /// size too. 1 at normal size, and whenever nothing just went off.
    pub fn loud(&self) -> f32 {
        if self.clock - self.recent.0 < 1.5 { self.recent.1.powf(0.6) } else { 1.0 }
    }

    /// Frame the camera that watches one's own explosion: tall ones need room.
    pub fn frame(&self, at: Vec3, pos: Vec3, tgt: Vec3) -> (Vec3, Vec3) {
        let own = self.booms.iter().flatten().filter(|b| b.o.with_y(at.y).distance(at) < 0.5).max_by_key(|b| b.id);
        let (kind, size, age) = match own {
            Some(b) if b.kind != CLASSIC => (b.kind, b.scale, b.t),
            _ => match self.classic.iter().rfind(|e| e.p.distance(at) < 0.5) {
                Some(e) => (CLASSIC, e.size, e.t),
                None => return (pos, tgt),
            },
        };
        let (far, up, t) = match kind {
            MUSHROOM => (1.9, 15.0, 2.6),
            FIREBALL => (0.5, 4.0, 1.5),
            SHOCKWAVE => (0.6, 0.0, 0.8),
            CLUSTER => (0.6, 1.0, 1.0),
            FIREWORKS => (1.0, 9.0, 1.4),
            CONFETTI => (0.3, 4.0, 1.0),
            CLASSIC => (0.0, 0.0, 1.0),
            _ => (0.1, 1.0, 1.0),
        };
        // the room a larger one needs, never closer than before
        let k = smooth(0.0, t, age);
        let far = ((1.0 + far) * size.powf(0.7) - 1.0).max(0.0) * k;
        (at + (pos - at) * Vec3::new(1.0 + far, 1.0 + far * 0.35, 1.0 + far), tgt + Vec3::Y * up * size * k)
    }

    /// Sound travels at its own speed: far away the picture comes first.
    pub fn play(&mut self, ear: Vec3, volume: f32) {
        for b in self.booms.iter_mut().flatten().filter(|b| !b.heard) {
            let d = b.o.distance(ear);
            if b.t < (d / 343.0).min(1.5) {
                continue;
            }
            b.heard = true;
            let v = volume * b.scale.powf(0.6).min(1.35) / (1.0 + (d / (70.0 * b.scale)).powi(2));
            if let (Some(Some(s)), true) = (self.sounds.get(b.kind as usize), v > 0.004) {
                macroquad::audio::play_sound(s, macroquad::audio::PlaySoundParams { looped: false, volume: v });
                // large ones are deeper
                macroquad::audio::set_sound_pitch(s, b.scale.powf(-0.28));
            }
        }
    }

    /// The strongest light for the world's shaders: position and reach, colour.
    /// All zero while nothing burns, and for CLASSIC, which never lit anything.
    pub fn light(&self, cam: Vec3, night: bool, soft: bool) -> (Vec4, Vec3) {
        let mut best = (0.0, Vec4::ZERO, Vec3::ZERO);
        for b in self.booms.iter().flatten() {
            let (col, k, reach) = light(b, soft);
            let y = match b.kind {
                MUSHROOM => cap(b.age()).0 * 0.55 * b.scale,
                FIREWORKS if b.age() > 0.85 => 14.0 * b.scale,
                _ => 3.0 * b.scale,
            };
            let at = b.o + Vec3::Y * y;
            let weight = k * reach / (reach + cam.distance(at));
            if weight > best.0 && k > 0.01 {
                best = (weight, at.extend(reach), Vec3::from(col) * k * if night { 2.4 } else { 0.40 });
            }
        }
        (best.1, best.2)
    }
}

impl Ring {
    fn radius(&self) -> f32 {
        self.width * 0.5 + self.r1 * ease(self.age / self.life, 2.4)
    }
}

// ---- marks on the ground ----

impl Fx {
    /// Leave the type's mark. Block World gets one tile per block.
    pub fn mark(&mut self, style: Style, at: Vec3, wet: bool, ground: &dyn Fn(f32, f32) -> f32) {
        let kind = style.known().kind;
        let k = self.drawn_size(style) * if kind == MUSHROOM && self.env.mp { 0.55 } else { 1.0 };
        if kind == CLASSIC || wet || at.y - ground(at.x, at.z) > 9.0 {
            return;
        }
        let mut m = Mark { mesh: bare(), gpu: None, at, r: 20.0 * k, age: 0.0, late: if kind == CLUSTER { 0.9 } else { 0.05 }, glow: None };
        let mut rng = self.rng | 1;
        let mut r = |a: f32, b: f32| a + (b - a) * rnd(&mut rng);
        let scorch = [0.05, 0.042, 0.036];
        let put = |mesh: &mut Mesh, x: f32, z: f32, rad: f32, tile: usize, c: [f32; 3], a: f32, add: f32, turn: f32| {
            drape(mesh, Vec3::new(at.x + x * k, at.y, at.z + z * k), rad * k, tile, c, a, add, turn, ground)
        };
        match kind {
            MUSHROOM => {
                put(&mut m.mesh, 0.0, 0.0, 17.0, SCORCH, [0.10, 0.08, 0.07], 0.75, 0.0, r(0.0, 6.0));
                put(&mut m.mesh, 0.0, 0.0, 8.0, SCORCH, scorch, 0.95, 0.0, r(0.0, 6.0));
            }
            FIREBALL => {
                put(&mut m.mesh, 0.0, 0.0, 11.0, SCORCH, [0.03, 0.028, 0.028], 0.92, 0.0, r(0.0, 6.0));
                let mut hot = bare();
                put(&mut hot, 0.0, 0.0, 8.5, CRACKS, [1.0, 0.34, 0.05], 0.9, 0.8, r(0.0, 6.0));
                m.glow = Some((hot, 14.0, None));
            }
            SHOCKWAVE => {
                // swept clean, pale
                let c = mix3(voxel::soil(at).unwrap_or(self.env.dust), [0.92, 0.90, 0.86], 0.6);
                put(&mut m.mesh, 0.0, 0.0, 17.0, SCORCH, c, 0.55, 0.0, r(0.0, 6.0));
            }
            CLUSTER => {
                put(&mut m.mesh, 0.0, 0.0, 4.5, SCORCH, scorch, 0.9, 0.0, r(0.0, 6.0));
                for i in 0..14 {
                    let (s, c) = (i as f32 * 2.399_963 + 0.25).sin_cos();
                    let d = 7.0 + 13.0 * (i as f32 / 13.0).sqrt();
                    put(&mut m.mesh, c * d, s * d, r(2.0, 3.2), SCORCH, scorch, 0.85, 0.0, r(0.0, 6.0));
                }
            }
            FIREWORKS => {
                let hue = r(0.0, 1.0);
                put(&mut m.mesh, 0.0, 0.0, 5.0, SCORCH, [0.16, 0.15, 0.15], 0.7, 0.0, r(0.0, 6.0));
                for i in 0..5 {
                    put(&mut m.mesh, r(-6.0, 6.0), r(-6.0, 6.0), r(1.4, 2.6), SCORCH, hue3(hue + i as f32 * 0.21), 0.55, 0.0, r(0.0, 6.0));
                }
            }
            PLASMA => {
                put(&mut m.mesh, 0.0, 0.0, 9.0, SCORCH, [0.07, 0.08, 0.14], 0.8, 0.0, r(0.0, 6.0));
                let mut hot = bare();
                put(&mut hot, 0.0, 0.0, 9.0, CRACKS, [0.15, 0.80, 1.0], 1.0, 0.7, r(0.0, 6.0));
                m.glow = Some((hot, 9.0, None));
            }
            CONFETTI => {
                // a breath of coloured powder; the paper lies on it by itself
                let hue = r(0.0, 1.0);
                for i in 0..6 {
                    let (s, c) = (i as f32 * 2.399_963).sin_cos();
                    let d = 2.4 * (i as f32).sqrt();
                    put(&mut m.mesh, c * d, s * d, r(2.5, 4.0), SCORCH, hue3(hue + i as f32 * 0.2), 0.42, 0.0, r(0.0, 6.0));
                }
            }
            _ => {
                // burnt squares
                let (cx, cz) = (at.x.floor(), at.z.floor());
                let n = (9.0 * k).round() as i32;
                for i in -n..n {
                    for j in -n..n {
                        let (x, z) = (cx + i as f32, cz + j as f32);
                        let d = ((i * i + j * j) as f32).sqrt() / n as f32;
                        let h = vn_hash(x, z, 5.0);
                        if d + h * 0.55 < 1.0 {
                            let k = 0.04 + 0.12 * (h * 4.0).floor() / 4.0;
                            tile(&mut m.mesh, [x, z, x + 1.0, z + 1.0], SOLID, [k, k * 0.9, k * 0.85], 0.85 - 0.45 * d, 0.0, ground);
                        }
                    }
                }
            }
        }
        self.rng = rng;
        if self.marks.len() == MAX_MARKS {
            self.marks.remove(0);
        }
        self.marks.push(m);
    }
}

fn bare() -> Mesh {
    Mesh { vertices: Vec::new(), indices: Vec::new(), texture: None }
}

fn corner(p: Vec3, uv: Vec2, c: [f32; 3], a: f32, k: Vec4) -> Vertex {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
    let mut v = Vertex::new2(p, uv, WHITE);
    v.color = [b(c[0]), b(c[1]), b(c[2]), b(a)];
    v.normal = k;
    v
}

/// One flat square [x0, z0, x1, z1] on the block under its middle.
fn tile(m: &mut Mesh, [x0, z0, x1, z1]: [f32; 4], t: usize, c: [f32; 3], a: f32, add: f32, ground: &dyn Fn(f32, f32) -> f32) {
    let flat = voxel::active().then(|| ground((x0 + x1) * 0.5, (z0 + z1) * 0.5));
    let b = m.vertices.len() as u16;
    for (x, z) in [(x0, z0), (x1, z0), (x1, z1), (x0, z1)] {
        let y = flat.unwrap_or_else(|| ground(x, z)) + 0.05;
        m.vertices.push(corner(Vec3::new(x, y, z), uv(t, 0.5, 0.5), c, a, Vec4::new(NO_GROUND, 0.0, FLAT, add)));
    }
    m.indices.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
}

/// A round picture laid over the ground.
fn drape(m: &mut Mesh, at: Vec3, r: f32, t: usize, c: [f32; 3], a: f32, add: f32, turn: f32, ground: &dyn Fn(f32, f32) -> f32) {
    let blocks = voxel::active();
    let step = if blocks { 1.0 } else { (r / 6.0).max(0.8) };
    let (x0, z0) = if blocks { (at.x.floor(), at.z.floor()) } else { (at.x, at.z) };
    let n = (r / step).ceil() as i32;
    let (s, co) = turn.sin_cos();
    for i in -n..n {
        for j in -n..n {
            let (cx, cz) = (x0 + (i as f32 + 0.5) * step, z0 + (j as f32 + 0.5) * step);
            // nothing beyond the picture, up a wall or down a cliff
            if (cx - at.x).hypot(cz - at.z) > r + step || m.vertices.len() > 60_000 {
                continue;
            }
            let mid = ground(cx, cz);
            if (mid - ground(at.x, at.z)).abs() > 7.0 {
                continue;
            }
            let b = m.vertices.len() as u16;
            for (dx, dz) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                let (x, z) = (x0 + (i as f32 + dx) * step, z0 + (j as f32 + dz) * step);
                let y = if blocks { mid } else { ground(x, z) } + 0.06;
                let (u, v) = ((x - at.x) / r, (z - at.z) / r);
                let (u, v) = (u * co - v * s, u * s + v * co);
                let p = uv(t, (u * 0.5 + 0.5).clamp(0.0, 1.0), (v * 0.5 + 0.5).clamp(0.0, 1.0));
                m.vertices.push(corner(Vec3::new(x, y, z), p, c, a, Vec4::new(NO_GROUND, 0.0, FLAT, add)));
            }
            m.indices.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
        }
    }
}

// ---- pictures ----

const TILE: usize = 128;
const GLOW: usize = 4;
const SPARK: usize = 5;
const SHELL: usize = 6;
const SOLID: usize = 7;
const SCORCH: usize = 8;
const SPLAT: usize = 9;
const BAND: usize = 10;
const CRACKS: usize = 11;

/// `k.z` of a vertex: how far a puff has broken up, or one of these.
const PLAIN: f32 = -1.0;
/// lies on the ground: drawn a little closer than it is
const FLAT: f32 = -2.0;

fn uv(t: usize, u: f32, v: f32) -> Vec2 {
    let m = 0.03;
    vec2(((t % 4) as f32 + m + u * (1.0 - 2.0 * m)) * 0.25, ((t / 4) as f32 + m + v * (1.0 - 2.0 * m)) * 0.25)
}

fn noise(x: f32, y: f32, s: f32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let (f, g) = (x - i, y - j);
    let (f, g) = (f * f * (3.0 - 2.0 * f), g * g * (3.0 - 2.0 * g));
    let h = |a: f32, b: f32| vn_hash(a, b, s);
    let (a, b) = (h(i, j) + (h(i + 1.0, j) - h(i, j)) * f, h(i, j + 1.0) + (h(i + 1.0, j + 1.0) - h(i, j + 1.0)) * f);
    a + (b - a) * g
}

fn fbm(x: f32, y: f32, s: f32) -> f32 {
    0.50 * noise(x, y, s) + 0.27 * noise(x * 2.1, y * 2.1, s + 1.0) + 0.15 * noise(x * 4.3, y * 4.3, s + 2.0) + 0.08 * noise(x * 8.7, y * 8.7, s + 3.0)
}

/// Four by four pictures: red is what a puff breaks up along, green its
/// shading, alpha its shape.
fn atlas() -> Image {
    let w = TILE * 4;
    let mut bytes = vec![0u8; w * w * 4];
    for t in 0..12 {
        let seed = 11.0 + t as f32 * 7.0;
        for py in 0..TILE {
            for px in 0..TILE {
                let (u, v) = ((px as f32 + 0.5) / TILE as f32, (py as f32 + 0.5) / TILE as f32);
                let (x, y) = (u * 2.0 - 1.0, v * 2.0 - 1.0);
                let r = x.hypot(y);
                let ang = y.atan2(x);
                let (mut n, mut g) = (1.0, 0.5);
                let a = match t {
                    0..=3 => {
                        n = fbm(x * 2.6 + 9.0, y * 2.6 + 9.0, seed);
                        // billows: round bright heads, dark seams
                        let b = |k: f32, s: f32| 1.0 - (noise(x * k + 5.0, y * k + 5.0, seed + s) * 2.0 - 1.0).abs();
                        let bil = 0.6 * b(2.4, 20.0) + 0.4 * b(5.2, 21.0);
                        g = 0.25 + 0.75 * bil * (0.6 + 0.6 * n);
                        let edge = 0.60 + 0.42 * fbm(ang.cos() * 1.7 + 4.0, ang.sin() * 1.7 + 4.0, seed + 9.0) + 0.16 * (bil - 0.5);
                        smooth(edge, edge * 0.42, r) * smooth(1.0, 0.86, r)
                    }
                    GLOW => ((-r * r * 5.5).exp() - 0.004).max(0.0) * smooth(1.0, 0.7, r),
                    SPARK => (-y * y * 9.0).exp() * smooth(0.0, 0.8, u) * smooth(1.0, 0.90, u) * smooth(1.0, 0.75, y.abs()),
                    SHELL => {
                        let rim = (-((r - 0.90) / 0.035).powi(2)).exp();
                        let inside = if r < 0.90 { 0.42 * (r / 0.90).powi(6) + 0.05 } else { 0.0 };
                        (rim + inside).min(1.0) * smooth(1.0, 0.97, r)
                    }
                    SCORCH => {
                        // rays that thin out
                        let ray = noise(ang.cos() * 5.0 + 9.0, ang.sin() * 5.0 + 9.0, seed) * 0.6 + noise(ang.cos() * 14.0 + 20.0, ang.sin() * 14.0 + 20.0, seed) * 0.4;
                        let edge = 0.42 + 0.62 * ray;
                        smooth(edge, edge * 0.25, r) * (0.72 + 0.4 * fbm(x * 5.0 + 7.0, y * 5.0 + 7.0, seed)) * smooth(1.0, 0.9, r)
                    }
                    SPLAT => {
                        let lobe = noise(ang.cos() * 3.2 + 9.0, ang.sin() * 3.2 + 9.0, seed);
                        let edge = 0.36 + 0.50 * lobe * lobe * 1.5;
                        let mut a = smooth(edge + 0.02, edge - 0.02, r);
                        for i in 0..14 {
                            let (s, c) = (i as f32 * 2.399_963).sin_cos();
                            let d = 0.55 + 0.38 * vn_hash(i as f32, 3.0, seed);
                            let k = 0.02 + 0.05 * vn_hash(i as f32, 4.0, seed);
                            a = f32::max(a, smooth(k + 0.015, k - 0.01, (x - c * d).hypot(y - s * d)));
                        }
                        a * smooth(1.0, 0.95, r)
                    }
                    // across a ring: soft behind, sharp in front
                    BAND => smooth(0.0, 0.85, u).powi(2) * smooth(1.0, 0.94, u),
                    CRACKS => {
                        let w = 0.35 * (fbm(x * 3.0 + 3.0, y * 3.0 + 3.0, seed) - 0.5);
                        let c = |k: f32, s: f32| 1.0 - ((noise((x + w) * k + 8.0, (y - w) * k + 8.0, seed + s) - 0.5).abs() * 16.0).min(1.0);
                        f32::max(c(2.8, 1.0), 0.7 * c(5.5, 2.0)) * smooth(0.95, 0.30, r)
                    }
                    _ => 1.0,
                };
                let o = ((t / 4 * TILE + py) * w + t % 4 * TILE + px) * 4;
                let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
                bytes[o..o + 4].copy_from_slice(&[b(n), b(g), 0, b(a)]);
            }
        }
    }
    Image { bytes, width: w as u16, height: w as u16 }
}

const VS: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying highp vec2 uv;
varying lowp vec4 color;
varying highp vec3 wpos;
varying highp vec4 k;
uniform mat4 Model;
uniform mat4 Projection;
uniform vec3 CamPos;
void main() {
    vec4 w = Model * vec4(position, 1.0);
    wpos = w.xyz;
    if (normal.z < -1.5) {
        // over the ground it lies on, however far away that is
        vec3 to = CamPos - w.xyz;
        w.xyz += to * min(0.02, 0.5 / max(length(to), 0.1));
    }
    gl_Position = Projection * w;
    color = color0 / 255.0;
    uv = texcoord;
    k = normal;
}"#;

/// `k`: ground height, heat, break-up, additive share. `Cfg`: opacity and
/// brightness of marks on the ground.
const FS: &str = r#"#version 100
#ifdef GL_ES
precision highp float;
#endif
varying highp vec2 uv;
varying lowp vec4 color;
varying highp vec3 wpos;
varying highp vec4 k;
uniform sampler2D Texture;
uniform vec3 CamPos;
uniform vec3 FogColor;
uniform vec2 FogRange;
uniform vec2 Cfg;
void main() {
    vec4 t = texture2D(Texture, uv);
    float a = t.a;
    vec3 c = color.rgb;
    if (k.z >= 0.0) {
        a = smoothstep(k.z * 0.85, k.z * 0.85 + 0.38, a * (0.55 + 0.9 * t.r));
        c *= 0.62 + 0.72 * t.g;
        // no hard line where a puff meets the ground
        a *= clamp((wpos.y - k.x) * 0.8 + 0.15, 0.0, 1.0);
    }
    a *= color.a * Cfg.x;
    if (a < 0.004) discard;
    float add = k.w;
    float heat = k.y * (0.30 + 1.25 * t.r) * (0.55 + 0.65 * t.a);
    float burn = smoothstep(0.08, 0.34, heat);
    if (burn > 0.0) {
        vec3 fire = clamp(vec3(heat * 2.7, heat * 1.55 - 0.24, heat * 1.3 - 0.86), 0.0, 1.0);
        c = mix(c, fire, burn);
        add = max(add, burn * 0.35);
    }
    c *= mix(Cfg.y, 1.0, add);
    float f = clamp((length(wpos - CamPos) - FogRange.x) / (FogRange.y - FogRange.x), 0.0, 1.0);
    f = f * f * (3.0 - 2.0 * f) * 0.94;
    // light carries further through haze than smoke does
    f *= 1.0 - 0.3 * max(burn, add);
    c = c * (1.0 - f) + FogColor * (f * (1.0 - add));
    gl_FragColor = vec4(c * a, a * (1.0 - add));
}"#;

impl Gfx {
    fn new() -> Option<Gfx> {
        use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Comparison, Equation, PipelineParams, UniformType};
        let params = MaterialParams {
            pipeline_params: PipelineParams {
                depth_write: false,
                depth_test: Comparison::LessOrEqual,
                color_blend: Some(BlendState::new(Equation::Add, BlendFactor::One, BlendFactor::OneMinusValue(BlendValue::SourceAlpha))),
                ..Default::default()
            },
            uniforms: vec![
                UniformDesc::new("CamPos", UniformType::Float3),
                UniformDesc::new("FogColor", UniformType::Float3),
                UniformDesc::new("FogRange", UniformType::Float2),
                UniformDesc::new("Cfg", UniformType::Float2),
            ],
            ..Default::default()
        };
        let mat = load_material(ShaderSource::Glsl { vertex: VS, fragment: FS }, params)
            .map_err(|e| eprintln!("boom: material failed ({e:?}), every explosion looks classic"))
            .ok()?;
        let tex = Texture2D::from_image(&atlas());
        tex.set_trilinear_mipmaps();
        let quads = (0..QUADS as u32).flat_map(|q| [0, 1, 2, 0, 2, 3].map(|i| (q * 4 + i) as u16)).collect();
        Some(Gfx { mat, tex, quads })
    }
}

// ---- drawing ----

/// Fire colours in five steps, for cubes.
fn ember(heat: f32) -> Option<[f32; 3]> {
    match heat {
        h if h > 0.85 => Some([1.0, 0.94, 0.62]),
        h if h > 0.62 => Some([1.0, 0.76, 0.22]),
        h if h > 0.40 => Some([1.0, 0.47, 0.08]),
        h if h > 0.22 => Some([0.72, 0.18, 0.05]),
        _ => None,
    }
}

impl Fx {
    /// The explosion the game always had. At NORMAL size and HIGH particles
    /// this is exactly what it always was.
    pub fn draw_classic(&self) {
        for e in &self.classic {
            let k = (e.t / KAMIKAZE_FX_DUR).clamp(0.0, 1.0);
            let fade = 1.0 - k;
            let (smoke_r, red_r, orange_r, core_r, ring_r) = kamikaze_fx_radii(e.t);
            let n = [8, 11, 16, 24][e.parts as usize];
            let ball = |r: f32, c: Color| draw_sphere_ex(e.p, r * e.size, None, c, DrawSphereParams { rings: n, slices: n, draw_mode: DrawMode::Triangles });
            ball(smoke_r, Color::new(0.14, 0.08, 0.06, fade * 0.58));
            ball(red_r, Color::new(0.95, 0.12, 0.04, fade * 0.80));
            ball(orange_r, Color::new(1.0, 0.45, 0.05, fade * 0.90));
            ball(core_r, Color::new(1.0, 0.92, 0.45, (1.0 - k * 1.65).max(0.0)));
            let r = ring_r * e.size;
            draw_cylinder_wires(e.p, r, r, 0.14, None, Color::new(1.0, 0.35, 0.06, fade * 0.85));
        }
    }

    /// Anything for `draw` to do?
    pub fn idle(&self) -> bool {
        self.parts.is_empty() && self.rings.is_empty() && self.marks.is_empty()
    }

    /// Everything but CLASSIC. Last in the world, so that smoke covers what is
    /// behind it.
    pub fn draw(&mut self, view: &View) {
        if self.idle() {
            return;
        }
        let Some(gfx) = self.gfx.take() else { return };
        self.draw_with(view, &gfx);
        self.gfx = Some(gfx);
    }

    fn draw_with(&mut self, view: &View, gfx: &Gfx) {
        let day = if view.night { 0.30 } else { 0.92 };
        gfx.mat.set_uniform("CamPos", view.pos);
        gfx.mat.set_uniform("FogColor", view.haze);
        gfx.mat.set_uniform("FogRange", view.fog);
        for m in self.marks.iter_mut() {
            let to = m.at - view.pos;
            if to.length() > 420.0 || to.dot(view.fwd) < -m.r {
                continue;
            }
            let gone = smooth(MARK_LIFE - 12.0, MARK_LIFE, m.age);
            gfx.mat.set_uniform("Cfg", vec2((1.0 - gone) * smooth(m.late, m.late + 0.9, m.age), day));
            gl_use_material(&gfx.mat);
            let up = |mesh: &mut Mesh| {
                let mut s = std::mem::replace(mesh, bare());
                s.texture = Some(gfx.tex.clone());
                StaticMesh::new(&s)
            };
            m.gpu.get_or_insert_with(|| up(&mut m.mesh)).draw();
            if let Some((mesh, secs, gpu)) = m.glow.as_mut().filter(|g| m.age < g.1) {
                gfx.mat.set_uniform("Cfg", vec2(1.0 - smooth(0.2, 1.0, m.age / *secs), 1.0));
                gl_use_material(&gfx.mat);
                gpu.get_or_insert_with(|| up(mesh)).draw();
            }
        }
        self.build(view);
        if !self.vs.is_empty() {
            gfx.mat.set_uniform("Cfg", vec2(1.0, 1.0));
            gl_use_material(&gfx.mat);
            let gl = unsafe { get_internal_gl() }.quad_gl;
            gl.texture(Some(&gfx.tex));
            gl.draw_mode(DrawMode::Triangles);
            for c in self.vs.chunks(QUADS * 4) {
                gl.geometry(c, &gfx.quads[..c.len() / 4 * 6]);
            }
        }
        gl_use_default_material();
    }

    /// Four corners per quad, far to near.
    fn build(&mut self, view: &View) {
        let vs = &mut self.vs;
        vs.clear();
        let fwd = view.fwd;
        let right = fwd.cross(view.up).try_normalize().unwrap_or(Vec3::X);
        let up = right.cross(fwd);
        let nk = if view.night { 0.52 } else { 1.0 };
        let amb = (view.haze * 0.5 + Vec3::new(0.58, 0.67, 0.82) * 0.5) * 0.92 * nk + 0.015;
        let sun = view.sun_col * 0.58 * nk;
        let sd = view.sun.normalize_or_zero();
        let quad = |vs: &mut Vec<Vertex>, p: [Vec3; 4], t: usize, c: [f32; 3], a: f32, k: Vec4| {
            for (p, (u, v)) in p.into_iter().zip([(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]) {
                vs.push(corner(p, uv(t, u, v), c, a, k));
            }
        };

        for r in self.rings.iter().filter(|r| r.age > 0.0) {
            let (r1, fade) = (r.radius(), 1.0 - r.age / r.life);
            let r0 = (r1 - r.width).max(0.0);
            let bright = self.booms[r.slot as usize].map_or(1.0, |b| b.bright);
            let a = r.a * bright * fade.min(1.0) * if view.night { 0.6 } else { 1.0 };
            for i in 0..RING_SEG {
                let j = (i + 1) % RING_SEG;
                // it passes behind trees and walls, not over them
                if (r.h[i] - r.h[j]).abs() > 1.2 + r1 * 0.06 || r.h[i].max(r.h[j]) > r.o.y + 1.5 + r1 * 0.12 {
                    continue;
                }
                let at = |i: usize, r1: f32| {
                    let (s, c) = (i as f32 / RING_SEG as f32 * std::f32::consts::TAU).sin_cos();
                    Vec3::new(r.o.x + c * r1, r.h[i] + 0.25, r.o.z + s * r1)
                };
                // and it does not blind when it sweeps past the eye
                let a = a * smooth(3.0, 26.0, at(i, (r0 + r1) * 0.5).distance(view.pos)).max(0.08);
                quad(vs, [at(i, r0), at(i, r1), at(j, r1), at(j, r0)], BAND, r.col, a, Vec4::new(NO_GROUND, 0.0, FLAT, r.add));
            }
        }

        // glow inside a cloud lights its smoke
        let mut fires = [(Vec3::ZERO, Vec3::ZERO, 1.0f32); MAX_BOOMS];
        for (f, b) in fires.iter_mut().zip(&self.booms) {
            if let Some(b) = b {
                let (c, k, _) = light(b, false);
                let (y, r) = if b.kind == MUSHROOM { (cap(b.age()).0 * b.scale, 11.0 * b.scale) } else { (2.0 * b.scale, 7.0 * b.scale) };
                *f = (b.o + Vec3::Y * y, Vec3::from(c) * k.min(1.3) * if view.night { 0.9 } else { 0.5 }, r);
            }
        }

        // what puffs cover, by how large they look
        let mut covers = [0.0f32; 16];
        let class = |cover: f32| (cover / 0.05).min(1.0) * 15.0;
        let covered = |s: f32, d: f32| {
            let across = |half: f32| (s / (d.max(0.3) * half)).min(1.0);
            across(view.half.x) * across(view.half.y)
        };
        // the last puffs before the eye thin out: inside a cloud one still
        // sees where one flies
        let near = |s: f32, dist: f32| smooth(s * 0.25, s * 1.15 + 1.0, dist);
        self.order.clear();
        for (i, p) in self.parts.iter().enumerate() {
            let to = p.p - view.pos;
            let d = to.dot(fwd);
            let r = p.s1.max(p.s0) * 1.5 + if matches!(p.look, Look::Puff(_) | Look::Glow | Look::Shell) { 0.0 } else { 4.0 };
            let seen = |x: f32, half: f32| x.abs() < d.max(0.0) * half + r * (1.0 + half);
            if p.age >= 0.0 && d > -r && seen(to.dot(right), view.half.x) && seen(to.dot(up), view.half.y) {
                self.order.push((d, i as u32));
                let s = p.size();
                if matches!(p.look, Look::Puff(_)) && near(s, to.length()) > 0.02 {
                    let c = covered(s, d);
                    covers[class(c) as usize] += c;
                }
            }
        }
        // small ones stay the longest: they make the shape, the large ones are
        // haze right before the eye
        let total = |keep: f32| covers.iter().enumerate().map(|(i, c)| c * keep.powf(i as f32 / 15.0)).sum::<f32>();
        let mut want = 1.0f32;
        while total(want) > FILL[self.level.min(3) as usize] && want > 0.001 {
            want *= 0.9;
        }
        // less at once, more again slowly
        self.keep = if want < self.keep { want } else { self.keep + (want - self.keep) * 0.05 };
        self.fill = total(self.keep);
        let keep = self.keep;
        self.order.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        for &(_, i) in &self.order {
            let p = &self.parts[i as usize];
            let u = (p.age / p.life).clamp(0.0, 1.0);
            let s = p.size();
            let to = p.p - view.pos;
            let dist = to.length();
            let mut a = p.a * if p.fade_in > 0.0 { (p.age / p.fade_in).min(1.0) } else { 1.0 };
            let late = ((u - p.hold) / (1.0 - p.hold).max(0.01)).clamp(0.0, 1.0);
            let base = mix3(p.c0, p.c1, u);
            let fire = fires[p.slot as usize];
            // fire is less bright for an eye in the middle of it
            let dim = if self.soft { 0.72 } else { 1.0 } * (0.55 + 0.45 * smooth(0.7, 2.2, fire.0.distance(view.pos) / fire.2));
            let shade = |n: Vec3| {
                let d = fire.0 - p.p;
                let near = fire.1 * (0.55 + 0.45 * n.dot(d.normalize_or_zero())) / (1.0 + d.length_squared() / (fire.2 * fire.2));
                amb * (0.72 + 0.28 * n.y) + sun * (n.dot(sd) * 0.55 + 0.45).max(0.0) + near
            };
            let tint = |c: [f32; 3], l: Vec3| [c[0] * l.x, c[1] * l.y, c[2] * l.z];
            match p.look {
                Look::Puff(t) => {
                    a *= near(s, dist);
                    if p.how == How::Stem {
                        a *= p.k[3];
                    }
                    let gone = late.powf(1.3);
                    a *= 1.0 - gone * 0.6;
                    if a < 0.01 {
                        continue;
                    }
                    // each puff has its place in the queue to leave
                    if keep < 1.0 {
                        let share = keep.powf(class(covered(s, to.dot(fwd))) / 15.0) * 1.1;
                        a *= ((share - (p.spin * 977.0).rem_euclid(1.0)) * 10.0).clamp(0.0, 1.0);
                    }
                    if a < 0.01 {
                        continue;
                    }
                    let (sn, cs) = p.rot.sin_cos();
                    let heat = p.heat * (-p.age / p.cool).exp() * dim;
                    let k = Vec4::new(p.ground, heat, gone * 0.98, p.add);
                    let mid = match self.booms[p.slot as usize] {
                        Some(b) if p.how == How::Cap => b.o + Vec3::Y * cap(b.age()).0 * b.scale,
                        Some(b) if p.how == How::Stem => b.o.with_y(p.p.y),
                        Some(b) => b.o,
                        None => p.p,
                    };
                    let out = (p.p - mid).normalize_or_zero();
                    for (x, y, uu, vv) in [(-1.0, -1.0, 0.0, 0.0), (1.0, -1.0, 1.0, 0.0), (1.0, 1.0, 1.0, 1.0), (-1.0, 1.0, 0.0, 1.0f32)] {
                        let (rx, ry) = (x * cs - y * sn, x * sn + y * cs);
                        let off = right * rx + up * ry;
                        // even over snow in full sun it is not pure white
                        let c = if p.lit { tint(base, shade((off * 0.55 + out * 0.8 - fwd * 0.25).normalize_or_zero())).map(|v| v.min(0.70)) } else { base };
                        vs.push(corner(p.p + off * s, uv(t as usize, uu, vv), c, a, k));
                    }
                }
                Look::Glow | Look::Shell | Look::Streak => {
                    a *= self.booms[p.slot as usize].map_or(1.0, |b| b.bright);
                    a *= (1.0 - late).powf(if p.look == Look::Glow { 1.5 } else { 1.0 });
                    // what fills the picture must not blind
                    let wide = s / dist.max(0.5);
                    a *= match p.look {
                        // a shell fades before it sweeps over the eye
                        Look::Shell => smooth(s * 0.4, s * 1.5, dist).max(0.12),
                        _ => (0.55 / wide.max(0.55)).powf(1.5),
                    };
                    if a < 0.01 {
                        continue;
                    }
                    let (t, h) = match p.look {
                        Look::Shell => (SHELL, 1.0),
                        Look::Streak => (GLOW, p.k[0]),
                        _ => (GLOW, 1.0),
                    };
                    // in front of the smoke that is born with it
                    let c = p.p - to * (0.6f32.min(s * 0.3) / dist.max(1.0));
                    let (x, y) = (right * s, up * s * h);
                    quad(vs, [c - x - y, c + x - y, c + x + y, c - x + y], t, base, a, Vec4::new(NO_GROUND, 0.0, PLAIN, p.add));
                }
                Look::Spark => {
                    a *= (1.0 - late * late) * if self.soft { 0.6 } else { 1.0 };
                    if p.k[1] > 0.0 && u > 0.6 {
                        // dying stars glitter
                        a *= 0.45 + 0.55 * (p.age * 26.0 + i as f32 * 1.7).sin().abs();
                    }
                    let along = p.v - fwd * p.v.dot(fwd);
                    let len = (along.length() * p.k[0]).max(s);
                    let ax = along.try_normalize().unwrap_or(right);
                    let side = ax.cross(fwd).try_normalize().unwrap_or(up);
                    // never thinner than a pixel or so
                    let w = (s * 1.6).max(dist * 0.0016);
                    let (head, tail) = (p.p + ax * w, p.p - ax * len * 1.6);
                    quad(vs, [tail - side * w, head - side * w, head + side * w, tail + side * w], SPARK, base, a, Vec4::new(NO_GROUND, 0.0, PLAIN, p.add));
                }
                Look::Flake => {
                    let (s1, c1) = p.rot.sin_cos();
                    let (s2, c2) = (p.k[1] + p.rot * 0.31).sin_cos();
                    let x = Vec3::new(c2, 0.0, s2);
                    let y = Vec3::new(-s2 * c1, s1, c2 * c1);
                    let n = x.cross(y);
                    let n = if n.dot(to) > 0.0 { -n } else { n };
                    let s = s.max(dist * 0.0026);
                    a *= 1.0 - late;
                    // thin paper lets the light through
                    let l = shade(n) * 0.6 + if view.night { 0.40 } else { 0.48 };
                    // glossy paper glints when it faces the sun
                    let glint = n.dot(sd).max(0.0).powi(12) * 0.5 * nk;
                    let c = tint(base, l).map(|v| v + glint);
                    let (x, y) = (x * s * 0.5, y * s * 0.5 * p.k[0]);
                    quad(vs, [p.p - x - y, p.p + x - y, p.p + x + y, p.p - x + y], SOLID, c, a, Vec4::new(NO_GROUND, 0.0, PLAIN, 0.0));
                }
                Look::Ribbon => {
                    a *= 1.0 - late;
                    let lying = p.wind == 0.0;
                    let (sy, cy) = p.k[1].sin_cos();
                    let flat = Vec3::new(cy, 0.0, sy);
                    let side = Vec3::new(-sy, 0.0, cy);
                    // in the air its tail follows where it came from
                    let along = if lying { flat } else { (flat * 0.5 - p.v * 0.25 + Vec3::Y * 0.6).normalize_or_zero() };
                    let w = s.max(dist * 0.0012);
                    let c = tint(base, shade(-fwd) * 0.6 + if view.night { 0.40 } else { 0.48 });
                    let at = |j: usize| {
                        let u = j as f32 / 9.0;
                        let t = u * 11.0 + if lying { 0.0 } else { p.age * 7.0 };
                        let curl = side * t.sin() + if lying { Vec3::ZERO } else { Vec3::Y.cross(side) * t.cos() };
                        p.p + along * u * p.k[0] + curl * 0.22
                    };
                    let across = if lying { side } else { (right * 0.4 + up * 0.6).normalize() } * w;
                    for j in 0..9 {
                        let (f, t) = (at(j), at(j + 1));
                        quad(vs, [f - across, t - across, t + across, f + across], SOLID, c, a, Vec4::new(NO_GROUND, 0.0, PLAIN, 0.0));
                    }
                }
                Look::Cube => {
                    let (mut c, mut at, mut s) = (p.p, base, s);
                    let mut lit = p.lit;
                    if p.k[1] > 0.0 {
                        // blocks move and shrink in steps
                        c = (c * 4.0).round() * 0.25;
                        s = (s * (1.0 - late * 0.9) * 4.0).ceil() * 0.25;
                        if let Some(e) = ember(p.heat * (-p.age / p.cool).exp() * dim) {
                            (at, lit) = (e, false);
                        }
                    } else {
                        s *= 1.0 - late;
                    }
                    // the nearest ones let one look out
                    a *= smooth(s * 1.2, s * 3.5, dist);
                    if a < 0.01 || s < 0.02 {
                        continue;
                    }
                    let h = s * 0.5;
                    let k = Vec4::new(NO_GROUND, 0.0, PLAIN, p.add);
                    for (n, x, y, dim) in [(Vec3::Y, Vec3::X, Vec3::Z, 1.0), (Vec3::X, Vec3::Y, Vec3::Z, 0.82), (Vec3::Z, Vec3::X, Vec3::Y, 0.68)] {
                        let n = if n.dot(to) > 0.0 { -n } else { n };
                        // only the sides that face the eye
                        if n.dot(c + n * h - view.pos) >= 0.0 {
                            continue;
                        }
                        let f = c + n * h;
                        let dim = if n.y < 0.0 { 0.55 } else { dim };
                        let col = if lit { tint(at, shade(n)) } else { at }.map(|v| v * dim);
                        let (x, y) = (x * h, y * h);
                        quad(vs, [f - x - y, f + x - y, f + x + y, f - x + y], SOLID, col, a, k);
                    }
                }
            }
        }
        for b in self.booms.iter().flatten().filter(|b| b.kind == PLASMA && b.age() > 0.1 && b.age() < 1.9) {
            arcs(vs, b, view, fwd);
        }
    }
}

/// Bolts between the core and the ground, redrawn nine times a second. There
/// are always as many, so they crawl instead of flashing.
fn arcs(vs: &mut Vec<Vertex>, b: &Boom, view: &View, fwd: Vec3) {
    let c = b.o + Vec3::Y * 1.6 * b.scale;
    let fade = 1.0 - smooth(1.1, 1.9, b.age());
    let reach = 11.0 * b.scale * ease((b.age() - 0.1) / 0.5, 2.0);
    for i in 0..9u32 {
        let mut s = (i + 1).wrapping_mul(0x9E37_79B9) ^ ((b.t * 9.0) as u32 + i).wrapping_mul(0x85EB_CA6B) ^ b.id;
        rnd(&mut s);
        let th = i as f32 / 9.0 * std::f32::consts::TAU + rnd(&mut s) * 0.5;
        let far = reach * (0.7 + 0.4 * rnd(&mut s));
        let end = Vec3::new(c.x + th.cos() * far, if i % 3 == 0 { c.y + far * 0.6 } else { b.g + 0.2 }, c.z + th.sin() * far);
        let mut from = c;
        for j in 1..=8 {
            let u = j as f32 / 8.0;
            let wob = far * 0.10 * (1.0 - (2.0 * u - 1.0).powi(2)) + 0.05;
            let jit = Vec3::new(rnd(&mut s) - 0.5, rnd(&mut s) - 0.3, rnd(&mut s) - 0.5) * 2.0 * wob;
            let to = c.lerp(end, u) + jit;
            let side = (to - from).cross(fwd).normalize_or_zero();
            let thin = (from - view.pos).length() * 0.0012;
            for (w, col, a) in [(0.42, [0.25, 0.45, 1.0], 0.45), (0.10, [0.86, 0.97, 1.0], 0.95)] {
                let w = side * (w * b.scale.sqrt() * (1.15 - 0.6 * u) + thin);
                for (p, v) in [(from - w, 0.0), (to - w, 0.0), (to + w, 1.0), (from + w, 1.0)] {
                    vs.push(corner(p, uv(SPARK, 0.84, v), col, a * fade, Vec4::new(NO_GROUND, 0.0, PLAIN, 0.6)));
                }
            }
            from = to;
        }
    }
}

// ---- sounds, all made here ----

struct Synth {
    rng: u32,
    lp: [f32; 3],
    ph: f32,
}

impl Synth {
    fn white(&mut self) -> f32 {
        rnd(&mut self.rng) * 2.0 - 1.0
    }
    /// noise below a cutoff given as filter share, slot `i`
    fn low(&mut self, i: usize, k: f32) -> f32 {
        let w = self.white();
        self.lp[i] += (w - self.lp[i]) * k;
        self.lp[i] / k.sqrt()
    }
    fn tone(&mut self, hz: f32) -> f32 {
        self.ph = (self.ph + hz / 22050.0).fract();
        (self.ph * std::f32::consts::TAU).sin()
    }
}

fn sound(kind: u8) -> Vec<u8> {
    let secs = [0.0, 5.0, 3.0, 1.4, 2.8, 3.2, 1.8, 1.3, 1.2][kind as usize];
    let n = (secs * 22050.0) as usize;
    let mut s = Synth { rng: 0x5EED_0000 | kind as u32, lp: [0.0; 3], ph: 0.0 };
    let mut hold = 0.0;
    let mut pcm = Vec::with_capacity(n * 2);
    for i in 0..n {
        let t = i as f32 / 22050.0;
        let e = |k: f32| (-t / k).exp();
        // a hit `at` seconds in: time since then
        let since = |at: f32| if t >= at { t - at } else { 1e9 };
        let v = match kind {
            MUSHROOM => {
                // crack, then a rumble that rolls away
                let roll = 0.75 + 0.25 * (t * 5.1).sin() * (t * 1.7).cos();
                s.low(0, 0.35) * 0.5 * e(0.10) + s.tone(30.0 + 38.0 * e(0.25)) * 0.75 * e(0.9) + s.low(1, 0.018) * 0.62 * roll * smooth(0.0, 0.15, t) * e(1.9)
            }
            FIREBALL => {
                let k = 0.04 + 0.12 * e(0.5);
                s.low(0, k) * 0.62 * smooth(0.0, 0.10, t) * e(0.85) + s.tone(52.0 + 30.0 * e(0.2)) * 0.5 * e(0.5)
                    + if s.white() > 0.997 { 0.35 * e(1.4) } else { 0.0 }
            }
            SHOCKWAVE => {
                // a dry crack with nothing after it but moving air
                s.white() * 0.75 * e(0.018) + s.low(0, 0.5) * 0.4 * e(0.07) + s.tone(70.0 + 140.0 * e(0.05)) * 0.6 * e(0.14)
                    + s.low(1, 0.09 + 0.1 * e(0.4)) * 0.22 * smooth(0.05, 0.25, t) * e(0.45)
            }
            CLUSTER => {
                let mut v = s.low(0, 0.22) * 0.65 * e(0.16) + s.tone(62.0) * 0.45 * e(0.22);
                let w = s.low(1, 0.38);
                for i in 0..14 {
                    let d = since(0.49 + i as f32 * 0.115);
                    if d < 0.6 {
                        v += w * (0.34 + 0.12 * vn_hash(i as f32, 1.0, 2.0)) * (-d / 0.05).exp();
                    }
                }
                v
            }
            FIREWORKS => {
                let mut v = s.low(0, 0.16) * 0.55 * e(0.12) + s.tone(85.0) * 0.4 * e(0.15);
                let w = s.low(1, 0.14);
                for i in 0..3 {
                    let d = since(0.85 + i as f32 * 0.62);
                    if d < 1.0 {
                        v += w * 0.55 * (-d / 0.10).exp();
                    }
                }
                // the crackle of the stars
                let c = if s.white() > 0.985 { s.white() } else { 0.0 };
                v + c * 0.55 * smooth(0.5, 1.2, t) * (1.0 - smooth(2.2, 3.1, t))
            }
            PLASMA => {
                let up = smooth(0.0, 0.10, t);
                let hz = if t < 0.10 { 200.0 + 6000.0 * t } else { 90.0 + 640.0 * (-(t - 0.10) / 0.16).exp() };
                let x = s.tone(hz * (1.0 + 0.02 * (t * 180.0).sin()));
                let buzz = (x * 3.0).clamp(-1.0, 1.0) * (0.6 + 0.4 * (t * 9.0 * 6.28).sin().signum());
                let z = if s.white() > 0.95 { s.white() } else { 0.0 };
                (buzz * 0.38 + z * 0.35) * up * e(0.55)
            }
            CONFETTI => {
                // cork, then two rising toots and paper
                let toot = |at: f32, hz: f32| {
                    let d = since(at);
                    if d < 0.22 { ((d * hz * 6.28).sin() + 0.5 * (d * hz * 12.57).sin()) * smooth(0.0, 0.02, d) * smooth(0.22, 0.12, d) } else { 0.0 }
                };
                s.tone(170.0 + 620.0 * e(0.03)) * 0.75 * e(0.05) + s.white() * 0.35 * e(0.02)
                    + (toot(0.16, 587.0) + toot(0.40, 784.0)) * 0.17 + s.low(0, 0.6) * 0.06 * smooth(0.1, 0.4, t) * e(0.6)
            }
            _ => {
                // an old console: noise held for ever longer steps, in 4 bits
                let every = 2 + (t * 34.0) as usize;
                if i % every == 0 {
                    hold = s.white();
                }
                let sq = s.tone(150.0 * e(0.35) + 28.0).signum() * 0.3;
                ((hold * 0.65 + sq) * (1.0 - (t * 12.0).floor() / 14.0).max(0.0) * 8.0).round() / 8.0 * 0.85
            }
        };
        // no click at either end
        let v = (v * 0.9 * (t * 900.0).min(1.0) * smooth(secs, secs - 0.12, t)).tanh();
        pcm.extend_from_slice(&((v * 32767.0) as i16).to_le_bytes());
    }
    let mut wav = Vec::with_capacity(44 + pcm.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + pcm.len() as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    wav.extend_from_slice(&22050u32.to_le_bytes());
    wav.extend_from_slice(&44100u32.to_le_bytes());
    wav.extend_from_slice(b"\x02\0\x10\0data");
    wav.extend_from_slice(&(pcm.len() as u32).to_le_bytes());
    wav.extend_from_slice(&pcm);
    wav
}

// ---- the preview next to the menu row ----

struct Preview {
    fx: Fx,
    rt: RenderTarget,
    prefs: Prefs,
    showing: u8,
    t: f32,
}

impl Fx {
    /// Draw the chosen explosion over and over into a small picture.
    pub fn preview(&mut self, dt: f32, prefs: Prefs) {
        let Some(gfx) = self.gfx.take() else { return };
        let mut pv = self.preview.take().unwrap_or_else(|| {
            let rt = render_target_ex(480, 360, RenderTargetParams { sample_count: 1, depth: true });
            rt.texture.set_filter(FilterMode::Linear);
            Box::new(Preview { fx: Fx::new(), rt, prefs, showing: CLASSIC, t: f32::MAX })
        });
        let ground = |_: f32, _: f32| 0.0;
        let secs = [2.8, 13.0, 6.5, 3.2, 4.6, 5.2, 2.9, 9.0, 3.6][pv.showing as usize] * SIZES[prefs.size as usize].powf(0.3);
        if pv.prefs != prefs || pv.t > secs {
            pv.prefs = prefs;
            pv.t = 0.0;
            pv.fx.classic.clear();
            pv.fx.booms = [None; MAX_BOOMS];
            pv.fx.parts.clear();
            pv.fx.rings.clear();
            pv.fx.rng = self.rng | 1;
            pv.fx.last = pv.showing;
            let style = pv.fx.pick(prefs);
            pv.showing = style.kind;
            rnd(&mut self.rng);
            pv.fx.start(style, Vec3::new(0.0, 1.0, 0.0), false, &ground, prefs);
        }
        let dt = dt.min(0.05);
        pv.t += dt;
        pv.fx.step(dt, &ground);
        let (far, high) = [(30.0, 3.0), (92.0, 23.0), (44.0, 10.0), (50.0, 3.0), (42.0, 4.0), (62.0, 15.0), (34.0, 3.0), (34.0, 7.0), (32.0, 4.0)][pv.showing as usize];
        // step back for a large one, but let it look large
        let (far, high) = (far * (0.6 + 0.4 * SIZES[prefs.size as usize]), high * SIZES[prefs.size as usize].sqrt());
        let turn = 0.5 + get_time() as f32 * 0.10;
        let pos = Vec3::new(turn.sin() * far, high * 0.6 + far * 0.18, turn.cos() * far);
        let tgt = Vec3::Y * high;
        set_camera(&Camera3D {
            position: pos,
            target: tgt,
            up: Vec3::Y,
            fovy: 45f32.to_radians(),
            aspect: Some(480.0 / 360.0),
            render_target: Some(pv.rt.clone()),
            ..Default::default()
        });
        let sky = Color::new(0.17, 0.22, 0.30, 1.0);
        clear_background(sky);
        draw_plane(Vec3::ZERO, vec2(400.0, 400.0), None, Color::new(0.20, 0.24, 0.22, 1.0));
        // a house and a van, to tell the size
        for (p, s, c) in [
            (Vec3::new(-15.0, 3.0, -9.0), Vec3::new(8.0, 6.0, 7.0), Color::new(0.40, 0.42, 0.46, 1.0)),
            (Vec3::new(13.0, 1.0, 7.0), Vec3::new(2.0, 2.0, 4.6), Color::new(0.50, 0.36, 0.26, 1.0)),
        ] {
            draw_cube(p, s, None, c);
            draw_cube(p + Vec3::Y * s.y * 0.5, Vec3::new(s.x, 0.1, s.z), None, Color::new(c.r * 1.25, c.g * 1.25, c.b * 1.25, 1.0));
        }
        pv.fx.draw_classic();
        let view = View {
            pos,
            fwd: (tgt - pos).normalize(),
            up: Vec3::Y,
            half: vec2(480.0 / 360.0, 1.0) * (45f32.to_radians() * 0.5).tan(),
            haze: Vec3::new(sky.r, sky.g, sky.b),
            fog: vec2(400.0, 900.0),
            sun: Vec3::new(0.5, 0.6, 0.4).normalize(),
            sun_col: Vec3::new(0.85, 0.80, 0.74),
            night: false,
        };
        if !pv.fx.idle() {
            pv.fx.draw_with(&view, &gfx);
        }
        self.preview = Some(pv);
        self.gfx = Some(gfx);
    }

    /// The picture made by `preview`, with a frame, in the menu.
    pub fn draw_preview_in(&self, r: Rect) {
        if let Some(pv) = &self.preview {
            draw_picture(&pv.rt.texture, pv.rt.texture.width() / pv.rt.texture.height(), r);
        }
    }

    pub fn draw_preview(&self, x: f32, y: f32) {
        let Some(pv) = &self.preview else { return };
        let w = (screen_width() - x - 16.0).min(372.0);
        if w < 150.0 {
            return;
        }
        let h = w * 0.75;
        let green = Color::new(0.45, 1.0, 0.6, 1.0);
        draw_rectangle(x, y, w, h + 30.0, Color::new(0.06, 0.08, 0.11, 0.95));
        let params = DrawTextureParams { dest_size: Some(vec2(w - 8.0, h - 6.0)), flip_y: true, ..Default::default() };
        draw_texture_ex(&pv.rt.texture, x + 4.0, y + 28.0, WHITE, params);
        draw_rectangle_lines(x, y, w, h + 30.0, 1.5, Color { a: 0.55, ..green });
        let p = &pv.prefs;
        let text = format!("{}  ·  {}  ·  {}", name(pv.showing), SIZE_NAMES[p.size as usize], QUALITY_TIER_NAMES[p.parts as usize]);
        draw_text(&text, x + 12.0, y + 20.0, 17.0, green);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL: Prefs = Prefs { kind: CLASSIC, size: NORMAL, parts: 3, soft: false };

    fn flat(_: f32, _: f32) -> f32 {
        0.0
    }

    fn style(kind: u8, size: u8) -> Style {
        Style { kind, size }
    }

    #[test]
    fn every_type_starts_plays_and_leaves_nothing() {
        for kind in 1..KINDS as u8 {
            for (size, parts) in [(0, 0), (1, 1), (1, 2), (2, 3), (3, 0), (3, 3)] {
                for mp in [false, true] {
                    let mut fx = Fx::new();
                    fx.env.mp = mp;
                    fx.env.wind = Vec3::X * 10.0;
                    fx.start(style(kind, size), Vec3::new(3.0, 1.0, 4.0), false, &flat, Prefs { parts, ..FULL });
                    let n = fx.parts.len();
                    assert!(n > 40 && n < CAPS[parts as usize] / 2, "{} {parts}: {n}", name(kind));
                    let (mut t, mut hidden) = (0.0, 0.0);
                    while fx.booms.iter().any(Option::is_some) || !fx.rings.is_empty() {
                        fx.step(1.0 / 60.0, &flat);
                        assert!(fx.parts.iter().all(|p| p.p.is_finite() && p.p.distance(Vec3::ZERO) < 400.0));
                        t += 1.0 / 60.0;
                        // the paper that lies around is in nobody's way
                        if fx.parts.iter().any(|p| matches!(p.look, Look::Puff(_))) {
                            hidden = t;
                        }
                        assert!(t < 24.0, "{} never ends", name(kind));
                    }
                    assert!(fx.parts.is_empty());
                    assert!(!mp || hidden < 8.5, "{} hides things for {hidden} s in multiplayer", name(kind));
                }
            }
        }
    }

    #[test]
    fn size_grows_the_picture_and_multiplayer_limits_it() {
        let reach = |kind: u8, size: u8, mp: bool| {
            let mut fx = Fx::new();
            fx.env.mp = mp;
            fx.start(style(kind, size), Vec3::Y, false, &flat, FULL);
            let mut far = 0.0f32;
            for _ in 0..90 {
                fx.step(1.0 / 60.0, &flat);
                far = fx.parts.iter().filter(|p| p.age > 0.0).map(|p| p.p.length() + p.size()).fold(far, f32::max);
            }
            far
        };
        for kind in 1..KINDS as u8 {
            let r: Vec<f32> = (0..4).map(|s| reach(kind, s, false)).collect();
            assert!(r.windows(2).all(|w| w[1] > w[0] * 1.15), "{}: {r:?}", name(kind));
            assert!(reach(kind, 3, true) < r[2] * 1.05, "{} is too large in multiplayer", name(kind));
        }
        let mut fx = Fx::new();
        assert_eq!([0, 1, 2, 3, 9].map(|s| fx.drawn_size(style(CLASSIC, s))), [0.65, 1.0, 1.45, 2.0, 1.0]);
        fx.env.mp = true;
        assert_eq!(fx.drawn_size(style(CLASSIC, 3)), MP_SIZE);
    }

    #[test]
    fn defaults_are_the_classic_explosion_and_nothing_else() {
        let p = Prefs::default();
        let mut fx = Fx::new();
        let s = fx.pick(p);
        assert_eq!(s, Style::PLAIN);
        fx.start(s, Vec3::Y * 3.0, false, &flat, p);
        fx.mark(s, Vec3::Y * 3.0, false, &flat);
        assert!(fx.idle() && fx.booms.iter().all(Option::is_none));
        assert_eq!((fx.classic[0].size, fx.classic[0].parts, fx.classic[0].p), (1.0, HIGH, Vec3::Y * 3.0));
        assert_eq!(fx.shake(Vec3::ZERO), 0.0);
        assert_eq!(fx.loud(), 1.0);
        assert_eq!(fx.light(Vec3::ZERO, true, false), (Vec4::ZERO, Vec3::ZERO));
        assert_eq!(fx.frame(Vec3::Y * 3.0, Vec3::X, Vec3::Z), (Vec3::X, Vec3::Z));
        fx.step(KAMIKAZE_FX_DUR + 0.01, &flat);
        assert!(fx.classic.is_empty());
        // the particle level reaches CLASSIC too
        fx.start(s, Vec3::Y, false, &flat, FULL);
        assert!(!fx.parts.is_empty());
    }

    #[test]
    fn a_higher_level_means_more_particles() {
        for kind in 1..KINDS as u8 {
            let n: Vec<usize> = (0..4)
                .map(|parts| {
                    let mut fx = Fx::new();
                    fx.start(style(kind, NORMAL), Vec3::Y, false, &flat, Prefs { parts, ..FULL });
                    fx.parts.len()
                })
                .collect();
            assert!(n.windows(2).all(|w| w[0] < w[1]), "{}: {n:?}", name(kind));
        }
    }

    #[test]
    fn the_pool_never_passes_its_cap_or_grows() {
        for parts in 0..4 {
            for size in 0..4 {
                let mut fx = Fx::new();
                let room = fx.parts.capacity();
                for i in 0..200 {
                    let kind = (i % KINDS) as u8;
                    fx.start(style(kind, size), Vec3::new(i as f32, 1.0, 0.0), false, &flat, Prefs { parts, ..FULL });
                    assert!(kind == CLASSIC || fx.parts.iter().any(|p| fx.booms[p.slot as usize].unwrap().id == fx.ids), "the newest one is missing");
                    fx.step(0.02, &flat);
                    assert!(fx.parts.len() <= CAPS[parts as usize]);
                    assert!(fx.rings.len() <= MAX_RINGS);
                }
                assert_eq!(fx.parts.capacity(), room);
            }
        }
    }

    fn eye(pos: Vec3, to: Vec3) -> View {
        View {
            pos,
            fwd: (to - pos).normalize(),
            up: Vec3::Y,
            half: vec2(16.0 / 9.0, 1.0) * 45f32.to_radians().tan(),
            haze: Vec3::ONE,
            fog: vec2(200.0, 1600.0),
            sun: Vec3::Y,
            sun_col: Vec3::ONE,
            night: false,
        }
    }

    #[test]
    fn smoke_never_covers_the_picture_too_often() {
        // eight of the largest, seen from between them
        let view = eye(Vec3::new(0.0, 10.0, 24.0), Vec3::new(0.0, 6.0, 0.0));
        for parts in 0..4u8 {
            let mut fx = Fx::new();
            for i in 0..8 {
                fx.start(style(MUSHROOM, 3), Vec3::new(i as f32 * 14.0 - 49.0, 1.0, 0.0), false, &flat, Prefs { parts, ..FULL });
            }
            let mut thinned = false;
            for _ in 0..240 {
                fx.step(1.0 / 60.0, &flat);
                fx.build(&view);
                thinned |= fx.keep < 0.9;
                // what is drawn: the share kept of what there would be
                assert!(fx.fill < FILL[parts as usize] * 1.05, "{parts}: {}", fx.fill);
            }
            assert!(thinned);
        }
        // one alone at normal size, from where one watches it, loses nothing
        let view = eye(Vec3::new(0.0, 10.0, 54.0), Vec3::new(0.0, 5.0, 0.0));
        let mut fx = Fx::new();
        fx.start(style(MUSHROOM, NORMAL), Vec3::Y, false, &flat, FULL);
        for _ in 0..240 {
            fx.step(1.0 / 60.0, &flat);
            fx.build(&view);
        }
        assert_eq!(fx.keep, 1.0);
    }

    /// `cargo test --release cost_table -- --ignored --nocapture`: the most
    /// quads, times the picture is covered by smoke, and time to move and lay
    /// out everything, for every type and level.
    #[test]
    #[ignore]
    fn cost_table() {
        let view = eye(Vec3::new(0.0, 10.0, 14.0), Vec3::new(0.0, 5.0, -40.0));
        for kind in 0..KINDS as u8 {
            for (parts, count, size) in [(0, 1, 1), (1, 1, 1), (2, 1, 1), (3, 1, 1), (2, 8, 1), (3, 8, 3)] {
                let (mut quads, mut fill, mut keep) = (0, 0.0f32, 1.0f32);
                let mut best = vec![f64::MAX; 300];
                for _ in 0..15 {
                    let mut fx = Fx::new();
                    for i in 0..count {
                        let at = Vec3::new((i as f32 - (count - 1) as f32 * 0.5) * 14.0, 1.0, -40.0);
                        fx.start(style(kind, size), at, false, &flat, Prefs { parts, ..FULL });
                    }
                    for b in best.iter_mut() {
                        let t = std::time::Instant::now();
                        fx.step(1.0 / 60.0, &flat);
                        if !fx.idle() {
                            fx.build(&view);
                        }
                        *b = b.min(t.elapsed().as_secs_f64() * 1e6);
                        quads = quads.max(fx.vs.len() / 4);
                        fill = fill.max(fx.fill);
                        keep = keep.min(fx.keep);
                    }
                }
                let most = best.iter().fold(0.0, |a: f64, &b| a.max(b));
                println!("{:15} x{count} size {size} level {parts}: {quads:5} quads, covered {fill:5.2}x, kept {keep:.2}, {most:4.0} us", name(kind));
            }
        }
    }

    #[test]
    fn eight_at_once_are_all_there() {
        for kind in 1..KINDS as u8 {
            for parts in 0..4 {
                let mut fx = Fx::new();
                for i in 0..8 {
                    fx.start(style(kind, 3), Vec3::new(i as f32 * 14.0, 1.0, 0.0), false, &flat, Prefs { parts, ..FULL });
                }
                assert!(fx.parts.len() <= CAPS[parts as usize]);
                for slot in 0..8 {
                    let n = fx.parts.iter().filter(|p| p.slot == slot).count();
                    assert!(n >= 25, "{} {parts}: number {slot} has {n} left", name(kind));
                }
            }
        }
    }

    #[test]
    fn at_most_three_flashes_a_second() {
        let mut fx = Fx::new();
        let mut seen: Vec<f32> = Vec::new();
        for i in 0..400 {
            if i % 4 == 0 {
                fx.start(style([FIREWORKS, CLUSTER, BLOCKY, MUSHROOM][i / 4 % 4], NORMAL), Vec3::Y, false, &flat, FULL);
            }
            for f in &fx.flashes {
                if !seen.contains(f) {
                    seen.push(*f);
                }
            }
            fx.step(0.03, &flat);
        }
        seen.sort_by(f32::total_cmp);
        assert!(seen.len() > 12);
        for w in seen.windows(4) {
            assert!(w[3] - w[0] > 1.0, "{w:?}");
        }
    }

    #[test]
    fn reduced_flashes_only_swell() {
        for kind in 1..KINDS as u8 {
            let mut fx = Fx::new();
            fx.start(style(kind, 3), Vec3::Y, false, &flat, Prefs { soft: true, ..FULL });
            assert!(!fx.booms[0].unwrap().flash);
            assert!(fx.parts.iter().filter(|p| p.look == Look::Glow).all(|p| p.a == 0.0));
            let (mut was, mut up) = (0.0, 0.0f32);
            for _ in 0..120 {
                fx.step(1.0 / 60.0, &flat);
                let k = fx.booms[0].map_or(0.0, |b| light(&b, true).1);
                up = up.max(k - was);
                was = k;
            }
            assert!(up < 0.08, "{} jumps by {up}", name(kind));
        }
    }

    #[test]
    fn paper_falls_drifts_with_the_wind_and_lies_there() {
        let mut fx = Fx::new();
        fx.env.wind = Vec3::X * 2.0;
        fx.start(style(CONFETTI, NORMAL), Vec3::Y, false, &flat, FULL);
        let paper = |fx: &Fx| -> Vec<Part> { fx.parts.iter().filter(|p| p.look == Look::Flake).copied().collect() };
        let mid = |v: &[Part]| v.iter().map(|p| p.p).sum::<Vec3>() / v.len() as f32;
        for _ in 0..90 {
            fx.step(1.0 / 60.0, &flat);
        }
        let up = mid(&paper(&fx));
        assert!(up.y > 5.0, "{up}");
        for _ in 0..480 {
            fx.step(1.0 / 60.0, &flat);
        }
        let v = paper(&fx);
        assert!(v.len() > 500, "the paper is gone after 9 s");
        let down = v.iter().filter(|p| p.p.y < 0.2 && p.v == Vec3::ZERO).count();
        assert!(down * 10 > v.len() * 6, "{down} of {} are down", v.len());
        assert!(mid(&v).x > up.x + 3.0, "no wind: {} {}", mid(&v), up);
    }

    #[test]
    fn random_covers_every_type_without_repeats() {
        let mut fx = Fx::new();
        let p = Prefs { kind: RANDOM, size: 2, ..FULL };
        let got: Vec<Style> = (0..300).map(|_| fx.pick(p)).collect();
        assert!((0..KINDS as u8).all(|k| got.contains(&style(k, 2))));
        assert!(got.windows(2).all(|w| w[0] != w[1]));
        assert_eq!(fx.pick(Prefs { kind: 77, ..FULL }), Style::PLAIN);
    }

    #[test]
    fn the_menu_goes_round_and_unknown_values_are_safe() {
        let mut p = Prefs::default();
        let mut seen = vec![];
        for _ in 0..KINDS + 1 {
            seen.push(p.kind);
            p.cycle(0, 1);
        }
        assert_eq!(p, Prefs::default());
        assert_eq!(seen.last(), Some(&RANDOM));
        p.cycle(0, -1);
        assert!(p.rows()[0].ends_with("RANDOM"));
        for row in 1..3 {
            let was = p;
            p.cycle(row, -1);
            assert_ne!(p, was);
            for _ in 0..3 {
                p.cycle(row, -1);
            }
            assert_eq!(p, was);
        }
        let odd = Prefs { kind: 99, size: 7, parts: 9, soft: true }.clamped();
        assert_eq!(odd, Prefs { kind: CLASSIC, size: NORMAL, parts: 3, soft: true });
        assert_eq!(style(200, 200).known(), Style::PLAIN);
    }

    #[test]
    fn a_wreck_is_small_and_classic_adds_nothing() {
        for kind in (0..KINDS as u8).chain([RANDOM]) {
            set_prefs(Prefs { kind, size: 3, ..Prefs::default() });
            let mut fx = Fx::new();
            fx.env.mp = true;
            fx.wreck(Vec3::Y * 60.0, &flat);
            assert!(kind != CLASSIC || fx.booms.iter().all(Option::is_none) && fx.classic.is_empty());
            assert!(fx.booms.iter().flatten().all(|b| b.scale <= SIZES[0]));
        }
        set_prefs(Prefs::default());
    }

    /// What is sent has to be what was drawn.
    #[test]
    fn random_is_settled_before_it_is_drawn_or_sent() {
        set_prefs(Prefs { kind: RANDOM, size: 3, ..Prefs::default() });
        let mut fx = Fx::new();
        for _ in 0..200 {
            let look = fx.choice();
            assert!((look.kind as usize) < KINDS && look == look.known() && look.size == 3);
        }
        set_prefs(Prefs::default());
    }

    #[test]
    fn undo_takes_back_only_the_last_one() {
        let mut fx = Fx::new();
        fx.start(style(PLASMA, 1), Vec3::Y, false, &flat, FULL);
        let n = fx.parts.len();
        fx.start(style(BLOCKY, 1), Vec3::Y, false, &flat, FULL);
        fx.undo();
        assert_eq!(fx.parts.len(), n);
        fx.start(Style::PLAIN, Vec3::Y, false, &flat, FULL);
        assert_eq!(fx.classic.len(), 1);
        fx.undo();
        assert!(fx.classic.is_empty() && fx.parts.len() == n);
    }

    #[test]
    fn sounds_are_loud_enough_but_never_clip() {
        for k in 1..KINDS as u8 {
            let w = sound(k);
            assert_eq!(&w[..4], b"RIFF");
            assert_eq!(u32::from_le_bytes(w[40..44].try_into().unwrap()) as usize, w.len() - 44);
            let pcm: Vec<f32> = w[44..].chunks(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect();
            let peak = pcm.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!(peak > 0.3 && peak < 0.999, "{}: {peak}", name(k));
            assert!(pcm[0].abs() < 0.02 && pcm.last().unwrap().abs() < 0.02);
        }
    }

    #[test]
    fn marks_are_capped_and_fit_their_index_type() {
        let mut fx = Fx::new();
        for i in 0..32 {
            fx.mark(style(1 + i % 8, i / 8), Vec3::new(i as f32, 0.5, 0.0), false, &flat);
            let m = fx.marks.last().unwrap();
            assert!(!m.mesh.vertices.is_empty() && m.mesh.vertices.len() < 65_000);
        }
        assert_eq!(fx.marks.len(), MAX_MARKS);
        fx.clear();
        fx.mark(style(MUSHROOM, 1), Vec3::ZERO, true, &flat);
        fx.mark(style(MUSHROOM, 1), Vec3::Y * 50.0, false, &flat);
        assert!(fx.marks.is_empty());
    }
}
