//! The arenas as they look, and what one runs into. Where things are is in
//! the server's table (room/mini/arena.rs), so that it can judge.
use super::super::*;
use super::geo::*;
use super::rules::{arena::*, film};
pub use super::rules::arena::{BOWL, DUNES, HEATH, LEA, YARD};
use ::std::cell::{Cell, RefCell};

/// squares of 1 m where nothing grows
const HALF: i32 = 150;

thread_local! {
    static HERE: Cell<Option<&'static Arena>> = const { Cell::new(None) };
    static BARE: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
}

/// Their entries behind those of data/worlds.json.
pub fn entries() -> impl Iterator<Item = WorldEntry> {
    ARENAS.iter().map(|a| WorldEntry { world: a.name.into(), races: vec!["FREESTYLE".into()], race_laps: Default::default(), race_fast: Default::default(), way_in: Default::default(), challenges: Vec::new(), challenge_targets: Default::default(), spots: Vec::new() })
}

/// Texture of the track, or the first one again.
fn track_texture(a: &Arena) -> Option<&'static str> {
    match a.game {
        DRIFT if a.dress => Some("assets/look/low/asphalt_c.jpg"),
        BIKES => Some("assets/look/low/grit_c.jpg"),
        _ => None,
    }
}

/// What a browser has to fetch for this arena besides the files of its map.
#[cfg(target_arch = "wasm32")]
pub fn files(world: &str) -> Option<(&'static str, Vec<String>)> {
    let a = named(world)?;
    Some((a.map, MATS.iter().map(|m| m.0).chain(track_texture(a)).map(str::to_string).collect()))
}

/// Shaders of what stands in an arena, or of the land around it: those of the
/// world with arena.glsl in them.
pub fn shaders(vs: &str, fs: &str, ground: bool) -> (String, String) {
    #[allow(unused_mut)]
    let mut own = include_str!("arena.glsl").to_string();
    // dev hook, as in light.rs
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(t) = crate::hook::var("BOSCO_GLSL").ok().and_then(|d| ::std::fs::read_to_string(d + "/arena.glsl").ok()) {
        own = t;
    }
    let (rock, things) = own.split_once("//THINGS\n").expect("two parts");
    let hi = |s: &str| s.replace("varying lowp vec2 uv;", "varying highp vec2 uv;");
    let (from, end) = ("    vec4 c = color * tex_c;\n", "#endif\n");
    assert!(fs.contains(from));
    let body = if ground {
        rock.split_once("//ROCK\n").expect("the rock").1.to_string()
    } else {
        format!("    float ar_kind = floor(v_nrm.w) - 2.0;\n    float ar_alpha = 1.0;\n{things}")
    };
    let i = fs.find(from).unwrap();
    let at = i + fs[i..].find(end).unwrap() + end.len();
    let mut fs = format!("{}{body}{}", &fs[..at], &fs[at..]);
    fs = fs.replacen("#version 100", if ground { "#version 100\n#define GROUND\n#define ARENA" } else { "#version 100\n#define ARENA\n#define AR(k) (abs(ar_kind - k) < 0.5)" }, 1);
    if !ground {
        // tracks have other things to say in `uv` than where the grain is
        let old = "    tex_c = texture2D(Texture, uv);\n";
        assert!(fs.contains(old));
        fs = fs.replace(old, "    if (v_nrm.w > 5.0 && v_nrm.w < 7.0) bump_uv = wpos.xz * 0.2;\n    tex_c = texture2D(Texture, bump_uv);\n");
    }
    (hi(vs), hi(&fs))
}

/// What things are made of: only the grain and the wear of these scans are
/// used, the colour is that of the thing. With repeats per metre and
/// strength.
const MATS: [(&str, f32, f32); 6] = [
    ("assets/look/low/plaster_c.jpg", 0.40, 0.55),
    ("assets/look/low/wood_c.jpg", 0.55, 1.0),
    ("assets/look/low/concrete_c.jpg", 0.30, 1.0),
    ("assets/look/low/grass_c.jpg", 0.36, 0.8),
    ("assets/look/low/metal_c.jpg", 0.45, 0.7),
    ("assets/look/low/gravel_c.jpg", 0.42, 0.8),
];

/// Which of them, and the number of arena.glsl for how it ages.
#[derive(Clone, Copy, PartialEq)]
struct Mat(usize, u8);
const CLOTH: Mat = Mat(0, 10);
const PEOPLE: Mat = Mat(0, 0);
const PAINTED: Mat = Mat(0, 5);
const TIMBER: Mat = Mat(1, 6);
const CONCRETE: Mat = Mat(2, 8);
const KERB: Mat = Mat(2, 9);
const TURF: Mat = Mat(3, 1);
const CHALK: Mat = Mat(3, 2);
const LOOSE: Mat = Mat(3, 10);
const METAL: Mat = Mat(4, 7);
const COATED: Mat = Mat(4, 12);
const STONES: Mat = Mat(5, 8);
/// earth on the ground, drawn over it
const SOIL: usize = 5;
const ROAD: f32 = 5.0;
const DIRT: f32 = 6.0;

/// The lights and darks of a scan around white.
async fn grain((path, _, strength): (&str, f32, f32)) -> Option<Texture2D> {
    let mut img = maps::read(path)?;
    let light = |p: &[u8]| p[0] as f32 * 0.3 + p[1] as f32 * 0.59 + p[2] as f32 * 0.11;
    let mean = (img.bytes.chunks_exact(4).map(|p| light(p) as f64).sum::<f64>() / (img.bytes.len() / 4).max(1) as f64).max(1.0) as f32;
    for p in img.bytes.chunks_exact_mut(4) {
        let l = 0.90 * (1.0 + (light(p) / mean - 1.0) * strength);
        p[..3].fill((l * 255.0).clamp(20.0, 255.0) as u8);
        p[3] = 255;
    }
    let t = Texture2D::from_image(&img);
    set_repeat(&t);
    t.set_trilinear_mipmaps();
    set_anisotropy(&t, 8);
    Some(t)
}

/// Any world begins: is it one of ours? Returns the map to load.
pub fn enter(world: &str) -> String {
    let here = named(world);
    HERE.set(here);
    let Some(a) = here else { return world.to_string() };
    let trodden = trodden(a);
    let bare = (0..4 * HALF * HALF).map(|i| {
        let (x, z) = ((i % (2 * HALF) - HALF) as f32 + 0.5, (i / (2 * HALF) - HALF) as f32 + 0.5);
        trodden.iter().any(|t| t.2 > 0.7 && t.0.distance_squared(vec2(x, z)) < (t.1 * 0.62).powi(2)) || match &a.field {
            Field::Air => false,
            Field::Pitch(p) => a.dress && x.abs() < p.half[0] + 3.0 && z.abs() < p.half[2] + p.goal[2] + 2.0,
            Field::Pens(p) => (0..PENS).any(|k| {
                let (ahead, across) = pen_local(k, x, z);
                ahead > p.near && ahead < p.far && across.abs() < p.half
            }),
            Field::Track(t) => {
                let (gx, gz, _) = t.grid;
                let yard = a.dress && (x - gx).abs() < 42.0 && (-6.0..24.0).contains(&(z - gz));
                yard || a.course().is_some_and(|c| c.nearest(x, z).1.abs() < c.half + 3.0)
            }
        }
    });
    BARE.set(bare.collect());
    a.map.to_string()
}

/// The landscape is made for the arena and lies around it.
pub fn active() -> bool {
    HERE.get().is_some_and(|a| !a.on_map)
}

/// Distance along the direction of a pen, and across it.
fn pen_local(pen: u8, x: f32, z: f32) -> (f32, f32) {
    let (s, c) = pen_angle(pen).sin_cos();
    (x * s + z * c, x * c - z * s)
}

/// The middle of that landscape is at the origin instead of along a course.
pub fn shift() -> f32 {
    if active() { -430.0 } else { 0.0 }
}

/// Height of the ground where the map would have `y`.
pub fn level(x: f32, z: f32, y: f32) -> f32 {
    if !active() {
        return y;
    }
    let u = ((x.hypot(z) - LEVEL_R - 8.0) / 130.0).clamp(0.0, 1.0);
    // (never -0)
    y * u * u * (3.0 - 2.0 * u) + 0.0
}

pub fn pad_at() -> Option<(Vec3, f32)> {
    HERE.get().map(|a| (Vec3::from(a.world([a.pad.0, 0.06, a.pad.1])), a.pad.2 + a.heading))
}

/// No trees and rocks where the game is.
pub fn taken(p: Vec3, r: f32) -> bool {
    active() && p.x.hypot(p.z) < 146.0 + r
}

/// No grass on a track or on the pitch.
pub fn bare(x: f32, z: f32) -> bool {
    let Some(a) = HERE.get() else { return false };
    let [x, _, z] = a.local([x, 0.0, z]);
    let (i, j) = (x.floor() as i32 + HALF, z.floor() as i32 + HALF);
    (0..2 * HALF).contains(&i) && (0..2 * HALF).contains(&j) && BARE.with_borrow(|b| b[(j * 2 * HALF + i) as usize])
}

/// A low wall or fence from `a` to `b`.
#[derive(Clone, Copy)]
struct Wall {
    a: Vec2,
    b: Vec2,
    top: f32,
}

/// Something round that stands there, narrower at the top.
#[derive(Clone, Copy)]
struct Pole {
    at: Vec2,
    r: f32,
    top: f32,
}

/// An arena with all that stands in it.
pub struct Site {
    pub at: &'static Arena,
    pub meshes: Vec<StaticMesh>,
    /// people and seats, who throw no shadow
    people: Vec<StaticMesh>,
    /// earth on the ground, drawn after it
    soil: Option<StaticMesh>,
    /// drawn last: one looks through it
    pub net: Option<StaticMesh>,
    walls: Vec<Wall>,
    poles: Vec<Pole>,
}

const WHITE_LINE: Color = Color::new(0.93, 0.94, 0.92, 1.0);
const WOOD: Color = Color::new(0.42, 0.31, 0.21, 1.0);
const STRAW: Color = Color::new(0.78, 0.64, 0.34, 1.0);
const STEEL: Color = Color::new(0.58, 0.60, 0.62, 1.0);
/// The bare soil of an arena; it goes with what the map has.
fn earth(a: &Arena) -> Color {
    match a.game {
        RIBBON => rgb(0.36, 0.30, 0.20),
        GOATS => rgb(0.43, 0.35, 0.22),
        DRIFT => rgb(0.52, 0.48, 0.41),
        BIKES => rgb(0.74, 0.50, 0.28),
        _ => rgb(0.45, 0.36, 0.24),
    }
}

/// of the two teams of DRONE BALL
pub const TEAM: [Color; 2] = [Color::new(0.16, 0.48, 1.0, 1.0), Color::new(1.0, 0.47, 0.08, 1.0)];
/// of the pens
pub const PEN_COL: [Color; 8] = [
    Color::new(0.90, 0.16, 0.13, 1.0),
    Color::new(0.16, 0.46, 0.95, 1.0),
    Color::new(1.0, 0.78, 0.10, 1.0),
    Color::new(0.18, 0.70, 0.32, 1.0),
    Color::new(0.62, 0.28, 0.85, 1.0),
    Color::new(1.0, 0.50, 0.10, 1.0),
    Color::new(0.12, 0.74, 0.76, 1.0),
    Color::new(0.95, 0.45, 0.68, 1.0),
];

struct Build {
    a: &'static Arena,
    /// what stands about, and what it is made of
    g: Vec<(Mat, Geo)>,
    mat: Mat,
    /// trodden earth, ragged at its edges
    soil: Geo,
    walls: Vec<Wall>,
    poles: Vec<Pole>,
}

/// So much worn: the shader reads it from the alpha.
fn worn(c: Color, k: f32) -> Color {
    Color { a: 1.0 - k.clamp(0.0, 1.0), ..c }
}

/// How much a pitch has suffered here, 0 to 1: before the goals, where the
/// ball is thrown in, along the lines.
fn trampled(p: &Pitch, x: f32, z: f32) -> f32 {
    let Pitch { half: [w, _, l], goal: [gw, ..] } = *p;
    let bell = |d: f32| (-d * d).exp();
    let end = l - z.abs();
    let mouth = 1.05 * bell(x / (gw * 0.95)) * bell((end - 1.0) / 5.5);
    let spot = 0.72 * bell(x.hypot(z) / 3.6);
    let lane = 0.26 * bell(x / (w * 0.42));
    let side = 0.62 * bell((w - x.abs()) / 1.6) + 0.42 * bell(end / 1.5);
    (mouth + spot + lane + side).min(1.0)
}

/// Places where feet and wheels have been: middle, size and how much.
/// Nothing grows in their middle.
fn trodden(a: &Arena) -> Vec<(Vec2, f32, f32)> {
    let on = |ang: f32, r: f32| vec2(ang.sin(), ang.cos()) * r;
    let mut v = Vec::new();
    match &a.field {
        Field::Air if a.dress => {
            v.extend((0..14).map(|i| (pylon(a, i).0, 3.6, 0.85)));
            v.extend((0..9).map(|i| (on(i as f32 * 0.698 + 0.3, a.r - 14.0), 4.6, 0.8)));
            v.extend((0..7).map(|i| (vec2(i as f32 * 5.0 - 15.0, a.r - 9.5), 5.2, 0.95)));
            v.extend((0..26).map(|i| (on(i as f32 * 2.399_963, a.r * (0.08 + 0.17 * i as f32).sqrt().min(0.95)), 2.0 + 3.5 * noise(i, 31), 0.55 + 0.3 * noise(i, 8))));
        }
        Field::Pens(p) if a.dress => {
            for k in 0..PENS {
                let d = pen_angle(k);
                v.extend([(on(d, p.near - 1.0), 6.5, 1.0), (on(d, p.near - 7.0), 5.5, 0.75), (on(d + 0.02, p.near - 14.0), 4.0, 0.6)]);
            }
            v.extend((0..6).map(|i| (lure(i).0, 5.0, 1.0)));
            v.extend((0..34).map(|i| (on(i as f32 * 2.399_963 + 1.0, 72.0 * ((i as f32 + 0.5) / 34.0).sqrt()), 1.8 + 3.0 * noise(i, 17), 0.5 + 0.35 * noise(i, 5))));
        }
        _ => {}
    }
    v
}

/// Where a pylon of the meadow stands, and its number for the rest.
fn pylon(a: &Arena, i: i32) -> (Vec2, f32) {
    // between the starting places, which are spread the same way
    let t = i as f32 * 2.399_963 + 0.3;
    let r = a.r * (0.2 + 0.6 * ((i as f32 + 0.5) / 14.0).sqrt());
    (vec2(t.sin() * r, t.cos() * r), 9.0 + 5.0 * noise(i, 4))
}

/// A trough or some straw in the pasture, and its direction.
fn lure(i: i32) -> (Vec2, f32) {
    let a = i as f32 * 1.047 + 0.2;
    (vec2(a.sin(), a.cos()) * (30.0 + 8.0 * noise(i, 1)), a)
}

fn noise(a: i32, b: i32) -> f32 {
    vn_hash(a as f32 * 0.731, b as f32 * 0.417, 3.7)
}

impl Build {
    fn geo(&mut self) -> &mut Geo {
        // people and seats throw no shadows of their own, the rows do
        let same = |m: Mat| m.0 == self.mat.0 && (m == PEOPLE) == (self.mat == PEOPLE);
        let i = self.g.iter().rposition(|g| same(g.0) && g.1.v.len() < 50_000).unwrap_or_else(|| {
            self.g.push((self.mat, Geo::default()));
            self.g.len() - 1
        });
        self.g[i].1.kind = self.mat.1 as f32 + 2.0;
        &mut self.g[i].1
    }

    /// Earth along a line, `half` wide to both sides; `k` is how much.
    fn trail(&mut self, line: &[Vec2], half: f32, k: f32) {
        self.soil.kind = 13.0;
        let col = earth(self.a);
        let n = line.len();
        let first = self.soil.v.len() as u16;
        for (i, p) in line.iter().enumerate() {
            let d = (line[(i + 1).min(n - 1)] - line[i.saturating_sub(1)]).normalize_or(Vec2::X);
            let out = if i == 0 || i == n - 1 { 0.0 } else { k };
            for (s, a) in [(-1.0, 0.0), (-0.45, out), (0.45, out), (1.0, 0.0)] {
                let q = *p + vec2(-d.y, d.x) * (half * s);
                self.soil.vert(vec3(q.x, 0.025, q.y), q, Color { a, ..col }, Vec3::Y, 0.92);
            }
        }
        for i in 0..n as u16 - 1 {
            for k in 0..3 {
                let a = first + i * 4 + k;
                self.soil.i.extend([a, a + 1, a + 5, a, a + 5, a + 4]);
            }
        }
    }

    /// A trodden place.
    fn spot(&mut self, p: Vec2, r: f32, k: f32) {
        self.soil.kind = 13.0;
        let col = earth(self.a);
        let first = self.soil.v.len() as u16;
        self.soil.vert(vec3(p.x, 0.028, p.y), p, Color { a: k, ..col }, Vec3::Y, 0.92);
        for i in 0..=14u16 {
            let (s, c) = (i as f32 / 14.0 * std::f32::consts::TAU).sin_cos();
            let wide = 0.8 + 0.4 * noise(i as i32 % 14, (p.x * 3.0 + p.y) as i32);
            for (f, a) in [(0.55, k), (1.0, 0.0)] {
                let q = p + vec2(s, c) * (r * f * wide);
                self.soil.vert(vec3(q.x, 0.028, q.y), q, Color { a, ..col }, Vec3::Y, 0.92);
            }
        }
        for i in 0..14 {
            let a = first + 1 + i * 2;
            self.soil.i.extend([first, a, a + 2, a, a + 1, a + 3, a, a + 3, a + 2]);
        }
    }

    /// Stones of a hand's size to a foot's, lying about; too small to hit.
    fn stones(&mut self, p: Vec2, n: i32, wide: f32, col: Color) {
        let was = ::std::mem::replace(&mut self.mat, STONES);
        for i in 0..n {
            let h = |k: i32| noise(i * 5 + k, (p.x * 7.0 + p.y * 3.0) as i32);
            let q = p + vec2(h(0) - 0.5, h(1) - 0.5) * (2.0 * wide);
            let r = 0.05 + 0.16 * h(2) * h(3);
            self.geo().ball(vec3(q.x, r * 0.3, q.y), vec3(r * (0.8 + h(4)), r * (0.55 + 0.4 * h(5)), r), 3, |_| mul(col, 0.75 + 0.45 * h(6)), 0.9);
        }
        self.mat = was;
    }

    fn pole(&mut self, x: f32, z: f32, r: f32, top: f32) {
        self.poles.push(Pole { at: vec2(x, z), r, top });
    }

    fn wall(&mut self, a: Vec2, b: Vec2, top: f32) {
        self.walls.push(Wall { a, b, top });
    }

    /// Posts and three rails.
    fn fence(&mut self, a: Vec2, b: Vec2, col: Color) {
        let was = ::std::mem::replace(&mut self.mat, TIMBER);
        let n = ((b - a).length() / 2.6).ceil().max(1.0) as i32;
        let at = |i: i32, y: f32| { let p = a.lerp(b, i as f32 / n as f32); vec3(p.x, y, p.y) };
        let yaw = (-(b - a).y).atan2((b - a).x);
        for i in 0..=n {
            let k = 0.85 + 0.25 * noise(at(i, 0.0).x as i32, at(i, 0.0).z as i32);
            self.geo().block(at(i, 0.62), vec3(0.06, 0.64, 0.06), yaw, mul(col, k));
        }
        for y in [0.42, 0.78, 1.12] {
            let (p, q) = (at(0, y), at(n, y));
            self.geo().block((p + q) * 0.5, vec3((q - p).length() * 0.5, 0.055, 0.022), yaw, mul(col, 0.95 + 0.1 * noise((y * 10.0) as i32, p.x as i32)));
        }
        self.wall(a, b, 1.2);
        self.mat = was;
    }

    /// Straw bales in a row.
    fn bales(&mut self, a: Vec2, b: Vec2, high: i32) {
        let was = ::std::mem::replace(&mut self.mat, LOOSE);
        let d = b - a;
        let n = (d.length() / 1.25).round().max(1.0) as i32;
        let yaw = (-d.y).atan2(d.x);
        for h in 0..high {
            for i in 0..n {
                let p = a.lerp(b, (i as f32 + 0.5) / n as f32);
                let k = 0.86 + 0.24 * noise(p.x as i32 * 3 + h, p.y as i32);
                let at = vec3(p.x, 0.30 + 0.6 * h as f32, p.y);
                self.geo().block(at, vec3(0.60, 0.30, 0.36), yaw + (k - 0.98) * 0.35, mul(STRAW, k));
                for s in [-0.25, 0.25] {
                    self.geo().block(at + Quat::from_rotation_y(yaw) * vec3(s, 0.0, 0.0), vec3(0.012, 0.305, 0.366), yaw, mul(STRAW, 0.55));
                }
            }
        }
        self.wall(a, b, 0.6 * high as f32);
        self.mat = was;
    }

    /// Stacks of tyres in two colours.
    fn tyres(&mut self, a: Vec2, b: Vec2) {
        let was = ::std::mem::replace(&mut self.mat, LOOSE);
        let n = ((b - a).length() / 0.72).round().max(1.0) as i32;
        for i in 0..=n {
            let p = a.lerp(b, i as f32 / n as f32);
            for h in 0..3 {
                let c = if i / 4 % 2 == 0 { rgb(0.07, 0.07, 0.075) } else if h == 1 { rgb(0.80, 0.80, 0.78) } else { rgb(0.72, 0.10, 0.08) };
                let y = 0.02 + 0.26 * h as f32;
                self.geo().tube(vec3(p.x, y, p.y), vec3(p.x, y + 0.23, p.y), 0.34, 0.34, 9, c, 0.85);
            }
        }
        self.wall(a, b, 0.8);
        self.mat = was;
    }

    /// A tent for the paddock.
    fn tent(&mut self, x: f32, z: f32, yaw: f32, col: Color) {
        self.mat = CLOTH;
        let m = Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), vec3(x, 0.0, z));
        let p = |x: f32, y: f32, z: f32| m.transform_point3(vec3(x, y, z));
        for (sx, sz) in [(-2.4, -2.0), (2.4, -2.0), (2.4, 2.0), (-2.4, 2.0)] {
            self.geo().tube(p(sx, 0.0, sz), p(sx, 2.4, sz), 0.04, 0.04, 6, STEEL, 0.4);
            let w = p(sx, 0.0, sz);
            self.pole(w.x, w.z, 0.08, 2.4);
        }
        let top = p(0.0, 3.4, 0.0);
        let c = [p(-2.5, 2.35, -2.1), p(2.5, 2.35, -2.1), p(2.5, 2.35, 2.1), p(-2.5, 2.35, 2.1)];
        for k in 0..4 {
            self.geo().tri([c[(k + 1) % 4], c[k], top], if k % 2 == 0 { col } else { WHITE_LINE }, 0.8);
            let d = Vec3::Y * 0.28;
            self.geo().quad([c[k] - d, c[(k + 1) % 4] - d, c[(k + 1) % 4], c[k]], col, 0.8);
        }
        self.mat = PAINTED;
        self.geo().block(p(0.0, 0.42, 1.2), vec3(1.6, 0.42, 0.35), yaw, rgb(0.28, 0.29, 0.31));
    }

    /// A box van, as solid as it looks.
    fn van(&mut self, x: f32, z: f32, yaw: f32, col: Color) {
        let q = Quat::from_rotation_y(yaw);
        let at = |v: Vec3| vec3(x, 0.0, z) + q * v;
        self.geo().block(at(vec3(0.0, 1.75, 0.7)), vec3(1.1, 1.25, 2.3), yaw, col);
        self.geo().block(at(vec3(0.0, 1.15, -2.3)), vec3(1.02, 0.65, 0.72), yaw, mul(col, 0.9));
        self.geo().block(at(vec3(0.0, 2.05, -2.0)), vec3(0.96, 0.32, 0.42), yaw, rgb(0.08, 0.11, 0.14));
        self.geo().block(at(vec3(0.0, 0.42, 0.0)), vec3(0.95, 0.12, 2.9), yaw, rgb(0.08, 0.08, 0.09));
        self.geo().block(at(vec3(1.105, 1.8, 0.7)), vec3(0.01, 0.35, 1.8), yaw, WHITE_LINE);
        self.geo().block(at(vec3(-1.105, 1.8, 0.7)), vec3(0.01, 0.35, 1.8), yaw, WHITE_LINE);
        for (sx, sz) in [(-0.98, -2.0), (0.98, -2.0), (-0.98, 1.9), (0.98, 1.9)] {
            self.geo().tube(at(vec3(sx - 0.13, 0.38, sz)), at(vec3(sx + 0.13, 0.38, sz)), 0.38, 0.38, 12, rgb(0.05, 0.05, 0.05), 0.9);
        }
        for s in [-1.1f32, 1.1] {
            let (a, b) = (at(vec3(s, 0.0, -3.0)), at(vec3(s, 0.0, 3.0)));
            self.wall(vec2(a.x, a.z), vec2(b.x, b.z), 3.0);
        }
        for e in [-3.0f32, 3.0] {
            let (a, b) = (at(vec3(-1.1, 0.0, e)), at(vec3(1.1, 0.0, e)));
            self.wall(vec2(a.x, a.z), vec2(b.x, b.z), 3.0);
        }
        let m = at(Vec3::ZERO);
        self.pole(m.x, m.z, 1.1, 3.0);
    }

    /// A mast with floodlights that look at the middle.
    fn mast(&mut self, x: f32, z: f32, h: f32) {
        let was = ::std::mem::replace(&mut self.mat, METAL);
        self.geo().tube(vec3(x, 0.0, z), vec3(x, h, z), 0.32, 0.16, 10, STEEL, 0.5);
        self.mat = CONCRETE;
        self.geo().block(vec3(x, 0.4, z), vec3(0.6, 0.4, 0.6), 0.0, rgb(0.55, 0.55, 0.53));
        self.mat = METAL;
        let yaw = x.atan2(z);
        let m = Mat4::from_rotation_translation(Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-0.45), vec3(x, h, z));
        self.geo().cube(m, vec3(1.9, 0.9, 0.10), rgb(0.20, 0.21, 0.23), 0.6);
        for i in 0..8 {
            let l = m * Mat4::from_translation(vec3((i % 4) as f32 * 0.9 - 1.35, (i / 4) as f32 * 0.8 - 0.4, -0.14));
            self.geo().cube(l, vec3(0.34, 0.28, 0.06), rgb(1.0, 0.99, 0.92), 0.25);
        }
        self.pole(x, z, 0.35, h);
        self.mat = was;
    }

    /// Steps with seats, and people on some of them; they look along -Z.
    fn stand(&mut self, at: Vec3, yaw: f32, wide: f32, rows: i32) {
        let q = Quat::from_rotation_y(yaw);
        let p = |x: f32, y: f32, z: f32| at + q * vec3(x, y, z);
        for r in 0..rows {
            let (y, z) = (0.45 * (r + 1) as f32, 0.85 * r as f32);
            self.mat = CONCRETE;
            self.geo().block(p(0.0, y * 0.5, z), vec3(wide, y * 0.5, 0.43), yaw, rgb(0.56, 0.57, 0.58));
            self.mat = PEOPLE;
            let n = (wide * 2.0 / 0.62) as i32;
            for i in 0..n {
                let x = -wide + 0.35 + i as f32 * 0.62;
                let h = noise(i * 3 + r * 71, (at.x + at.z) as i32);
                let seat = if (i / 9 + r / 3) % 2 == 0 { rgb(0.13, 0.28, 0.50) } else { rgb(0.80, 0.81, 0.80) };
                self.geo().block(p(x, y + 0.16, z + 0.18), vec3(0.24, 0.17, 0.05), yaw, seat);
                if h > 0.45 {
                    let hue = noise(i * 7, r * 13);
                    let c = PEN_COL[(hue * 7.99) as usize];
                    let c = Color::new(c.r * 0.55 + 0.18, c.g * 0.55 + 0.18, c.b * 0.55 + 0.18, 1.0);
                    self.geo().block(p(x, y + 0.34, z + 0.02), vec3(0.19, 0.30, 0.12), yaw + (hue - 0.5) * 0.5, c);
                    let skin = mul(rgb(0.86, 0.66, 0.52), 0.55 + 0.45 * noise(r, i));
                    self.geo().ball(p(x, y + 0.77, z), Vec3::splat(0.115), 4, |n| if n.y > 0.35 { rgb(0.16, 0.11, 0.08) } else { skin }, 0.9);
                }
            }
        }
        let back = 0.85 * rows as f32;
        for (a, b) in [((-wide, -0.4), (wide, -0.4)), ((-wide, -0.4), (-wide, back)), ((wide, -0.4), (wide, back)), ((-wide, back), (wide, back))] {
            let (a, b) = (p(a.0, 0.0, a.1), p(b.0, 0.0, b.1));
            self.wall(vec2(a.x, a.z), vec2(b.x, b.z), 0.45 * rows as f32 + 0.9);
        }
        self.mat = PAINTED;
    }

    /// A banner between two posts over a track or beside it.
    fn gantry(&mut self, a: Vec3, b: Vec3, y: f32, col: Color) {
        let was = ::std::mem::replace(&mut self.mat, METAL);
        for p in [a, b] {
            self.geo().tube(p, p + Vec3::Y * (y + 1.3), 0.16, 0.16, 8, STEEL, 0.4);
            self.pole(p.x, p.z, 0.2, y + 1.3);
        }
        let d = b - a;
        let yaw = (-d.z).atan2(d.x);
        let m = (a + b) * 0.5 + Vec3::Y * (y + 0.6);
        self.mat = PAINTED;
        self.geo().block(m, vec3(d.length() * 0.5, 0.6, 0.10), yaw, col);
        let n = (d.length() / 0.8) as i32;
        for i in 0..n {
            for r in 0..2 {
                if (i + r) % 2 == 0 {
                    let q = Quat::from_rotation_y(yaw) * vec3((i as f32 + 0.5) * d.length() / n as f32 - d.length() * 0.5, 0.42 - 0.24 * r as f32, 0.0);
                    self.geo().block(m + q, vec3(d.length() / n as f32 * 0.5, 0.12, 0.115), yaw, WHITE_LINE);
                }
            }
        }
        self.mat = was;
    }
}

// ---- the arenas ----

/// Air-race pylons of cloth to fly around, and straw at the edge.
fn meadow(b: &mut Build) {
    for (p, r, k) in trodden(b.a) {
        b.spot(p, r, k);
    }
    let (edge, dress) = (b.a.r, b.a.dress);
    for i in 0..if dress { 14 } else { 0 } {
        let (Vec2 { x, y: z }, h) = pylon(b.a, i);
        b.mat = CLOTH;
        let col = [rgb(0.86, 0.12, 0.10), rgb(0.95, 0.60, 0.06), rgb(0.12, 0.35, 0.80)][i as usize % 3];
        for k in 0..7 {
            let (u, w) = (k as f32 / 7.0, (k + 1) as f32 / 7.0);
            let c = if k % 2 == 0 { col } else { WHITE_LINE };
            b.geo().tube(vec3(x, h * u, z), vec3(x, h * w, z), 1.25 - 0.95 * u, 1.25 - 0.95 * w, 16, c, 0.7);
        }
        b.geo().tube(vec3(x, 0.0, z), vec3(x, 0.12, z), 1.5, 1.45, 16, rgb(0.14, 0.14, 0.15), 0.9);
        b.pole(x, z, 1.25, h);
        b.stones(vec2(x, z), 5, 3.0, rgb(0.52, 0.50, 0.46));
    }
    b.mat = PAINTED;
    // the pylons of the edge, with a flag
    for i in 0..24 {
        let a = i as f32 / 24.0 * std::f32::consts::TAU;
        let (s, c) = a.sin_cos();
        let (x, z) = (s * edge, c * edge);
        b.geo().tube(vec3(x, 0.0, z), vec3(x, 5.0, z), 0.05, 0.03, 6, WHITE_LINE, 0.5);
        let (p, d) = (vec3(x, 4.9, z), vec3(c, 0.0, -s));
        b.geo().tri([p, p - Vec3::Y * 0.9, p + d * 1.7 - Vec3::Y * 0.5], if i % 2 == 0 { rgb(0.95, 0.60, 0.06) } else { rgb(0.86, 0.12, 0.10) }, 0.8);
        b.pole(x, z, 0.08, 5.0);
    }
    if !dress {
        return;
    }
    for i in 0..9 {
        let a = i as f32 * 0.698 + 0.3;
        let r = edge - 14.0;
        let (p, d) = (vec2(a.sin() * r, a.cos() * r), vec2(a.cos(), -a.sin()));
        b.bales(p - d * 2.5, p + d * 2.5, 1 + i % 2);
    }
    b.stand(vec3(0.0, 0.0, edge - 6.0), 0.0, 16.0, 6);
}

/// The pitch, its lines, the posts of the cage and what stands around it.
/// The net itself is see-through and has a mesh of its own.
fn cage(b: &mut Build, pitch: &Pitch) -> Geo {
    let Pitch { half: [w, h, l], goal: [gw, gh, gd] } = *pitch;
    let dress = b.a.dress;
    // mown in stripes, worn where they play; corners every metre or two
    b.mat = TURF;
    let n = 20;
    for i in 0..if dress { n } else { 0 } {
        let (z0, z1) = (-l + 2.0 * l * i as f32 / n as f32, -l + 2.0 * l * (i + 1) as f32 / n as f32);
        let col = if i % 2 == 0 { rgb(0.255, 0.355, 0.155) } else { rgb(0.315, 0.425, 0.195) };
        let (nx, nz) = ((2.0 * w) as u16, ((z1 - z0) as u16 / 2).max(1));
        let g = b.geo();
        let first = g.v.len() as u16;
        for k in 0..=nz {
            for m in 0..=nx {
                let (x, z) = (-w + 2.0 * w * m as f32 / nx as f32, z0 + (z1 - z0) * k as f32 / nz as f32);
                g.vert(vec3(x, 0.03, z), vec2(x, z), worn(col, trampled(pitch, x, z)), Vec3::Y, 0.92);
            }
        }
        for k in 0..nz {
            for m in 0..nx {
                let a = first + k * (nx + 1) + m;
                g.i.extend([a, a + nx + 1, a + nx + 2, a, a + nx + 2, a + 1]);
            }
        }
    }
    if dress {
        // earth all around it, where the ball boys walk
        let (x, z) = (w + 1.6, l + 1.4);
        for s in [-1.0f32, 1.0] {
            let along: Vec<Vec2> = (0..=26).map(|i| vec2(s * x, -z - 3.0 + (2.0 * z + 6.0) * i as f32 / 26.0)).collect();
            b.trail(&along, 2.9, 1.0);
            let across: Vec<Vec2> = (0..=16).map(|i| vec2(-x - 3.0 + (2.0 * x + 6.0) * i as f32 / 16.0, s * z)).collect();
            b.trail(&across, 2.9, 1.0);
            b.spot(vec2(0.0, s * (l + gd * 0.6)), gw + 3.0, 1.0);
            b.trail(&(0..=20).map(|i| vec2(s * (w + 11.5), -46.0 + 92.0 * i as f32 / 20.0)).collect::<Vec<_>>(), 3.0, 0.8);
        }
    }
    // a map's own pitch has its own lines
    let line = |b: &mut Build, x0: f32, z0: f32, x1: f32, z1: f32, c: Color| {
        if dress {
            b.mat = CHALK;
            // in pieces, for the wear
            let long = (x1 - x0).max(z1 - z0);
            let n = (long / 2.0).ceil() as i32;
            for i in 0..n {
                let (u, v) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
                let at = |x: f32, z: f32| (vec3(x, 0.05, z), worn(c, trampled(pitch, x, z)));
                let q = if x1 - x0 > z1 - z0 {
                    let (a, e) = (x0 + long * u, x0 + long * v);
                    [at(a, z1), at(e, z1), at(e, z0), at(a, z0)]
                } else {
                    let (a, e) = (z0 + long * u, z0 + long * v);
                    [at(x0, e), at(x1, e), at(x1, a), at(x0, a)]
                };
                let g = b.geo();
                let k = q.map(|(p, c)| g.vert(p, vec2(p.x, p.z), c, Vec3::Y, 0.8));
                g.i.extend([k[0], k[1], k[2], k[0], k[2], k[3]]);
            }
            b.mat = COATED;
        }
    };
    line(b, -w, -0.10, w, 0.10, WHITE_LINE);
    b.mat = COATED;
    for s in [-1.0f32, 1.0] {
        let t = TEAM[(s < 0.0) as usize];
        line(b, -w, s * l - 0.12, w, s * l + 0.12, WHITE_LINE);
        line(b, s * w - 0.12, -l, s * w + 0.12, l, WHITE_LINE);
        // the area before the goal, and the floor in it
        line(b, -gw - 5.0, s * (l - 12.0) - 0.1, gw + 5.0, s * (l - 12.0) + 0.1, WHITE_LINE);
        for x in [-gw - 5.0, gw + 5.0] {
            let (a, c) = (s * (l - 12.0), s * l);
            line(b, x - 0.1, a.min(c), x + 0.1, a.max(c), WHITE_LINE);
        }
        let (a, c) = (s * l, s * (l + gd));
        line(b, -gw, a.min(c), gw, a.max(c), mul(t, 0.55));
        // its frame
        for x in [-gw, gw] {
            b.geo().tube(vec3(x, 0.0, s * l), vec3(x, gh, s * l), 0.22, 0.22, 10, t, 0.35);
            b.geo().tube(vec3(x, gh, s * l), vec3(x, gh * 0.9, s * (l + gd)), 0.10, 0.10, 6, t, 0.4);
            b.geo().tube(vec3(x, 0.0, s * (l + gd)), vec3(x, gh * 0.9, s * (l + gd)), 0.10, 0.10, 6, t, 0.4);
        }
        b.geo().tube(vec3(-gw, gh, s * l), vec3(gw, gh, s * l), 0.22, 0.22, 10, t, 0.35);
        b.geo().tube(vec3(-gw, gh * 0.9, s * (l + gd)), vec3(gw, gh * 0.9, s * (l + gd)), 0.10, 0.10, 6, t, 0.4);
    }
    // circle in the middle
    for i in 0..if dress { 48 } else { 0 } {
        let at = |k: i32, r: f32| { let (s, c) = (k as f32 / 48.0 * std::f32::consts::TAU).sin_cos(); vec3(s * r, 0.05, c * r) };
        b.mat = CHALK;
        b.geo().quad([at(i, 9.1), at(i + 1, 9.1), at(i + 1, 8.9), at(i, 8.9)], worn(WHITE_LINE, 0.34), 0.8);
    }
    // the posts stand in concrete
    b.mat = CONCRETE;
    for i in 0..=10 {
        for x in [-w - 0.1, w + 0.1] {
            b.geo().block(vec3(x, 0.10, -l + 0.2 * l * i as f32), vec3(0.30, 0.12, 0.30), 0.0, rgb(0.60, 0.59, 0.56));
        }
    }
    for z in [-l - 0.1, l + 0.1] {
        for x in [-w * 0.5, w * 0.5] {
            b.geo().block(vec3(x, 0.10, z), vec3(0.30, 0.12, 0.30), 0.0, rgb(0.60, 0.59, 0.56));
        }
    }
    b.mat = METAL;
    // posts and beams
    let posts = 10;
    for i in 0..=posts {
        let z = -l + 2.0 * l * i as f32 / posts as f32;
        for x in [-w - 0.1, w + 0.1] {
            b.geo().tube(vec3(x, 0.0, z), vec3(x, h, z), 0.12, 0.10, 8, STEEL, 0.4);
        }
        if i % 2 == 0 {
            b.geo().tube(vec3(-w, h, z), vec3(w, h, z), 0.05, 0.05, 6, STEEL, 0.4);
        }
    }
    for x in [-w, -w * 0.5, w * 0.5, w] {
        for z in [-l - 0.1, l + 0.1] {
            b.geo().tube(vec3(x, 0.0, z), vec3(x, h, z), 0.12, 0.10, 8, STEEL, 0.4);
        }
    }
    for y in [h * 0.5, h] {
        for s in [-1.0f32, 1.0] {
            b.geo().tube(vec3(s * w, y, -l), vec3(s * w, y, l), 0.06, 0.06, 6, STEEL, 0.4);
            b.geo().tube(vec3(-w, y, s * l), vec3(w, y, s * l), 0.06, 0.06, 6, STEEL, 0.4);
        }
    }
    // boards at the foot of the net
    b.mat = PAINTED;
    let boards = [rgb(0.12, 0.30, 0.55), rgb(0.88, 0.88, 0.86), rgb(0.80, 0.16, 0.12), rgb(0.10, 0.11, 0.13), rgb(0.93, 0.70, 0.12)];
    let bn = if dress { (l / 2.5) as usize } else { 0 };
    for i in 0..bn {
        let z = -l + 2.5 + 5.0 * i as f32;
        for s in [-1.0f32, 1.0] {
            let c = boards[(i * 3 + (s > 0.0) as usize * 2) % 5];
            b.geo().block(vec3(s * (w + 0.28), 0.55, z), vec3(0.05, 0.50, 2.45), 0.0, c);
            for k in 0..3 {
                let light = c.r + c.g + c.b > 1.5;
                let ink = if light { rgb(0.10, 0.12, 0.16) } else { WHITE_LINE };
                b.geo().block(vec3(s * (w + 0.225), 0.55, z - 1.2 + 1.2 * k as f32), vec3(0.012, 0.16, 0.42 - 0.1 * k as f32), 0.0, ink);
            }
        }
    }
    for s in if dress { &[-1.0f32, 1.0][..] } else { &[] }.iter().copied() {
        b.stand(vec3(s * (w + 14.0), 0.0, -24.0), s * -1.571 + std::f32::consts::PI, 20.0, 9);
        b.stand(vec3(s * (w + 14.0), 0.0, 24.0), s * -1.571 + std::f32::consts::PI, 20.0, 9);
        for z in [-54.0, 54.0] {
            b.mast(s * (w + 9.0), z, 27.0);
        }
    }
    // the net: a wire every so often, so thin that one looks through it
    let mut net = Geo::default();
    let wire = Color::new(0.75, 0.78, 0.80, 0.34);
    let mut sheet = |o: Vec3, u: Vec3, v: Vec3, gap: f32, t: f32| {
        let (nu, nv) = ((u.length() / gap).round() as i32, (v.length() / gap).round() as i32);
        let (du, dv) = (u.normalize() * t, v.normalize() * t);
        for i in 0..=nu {
            let p = o + u * (i as f32 / nu as f32);
            net.quad([p - du, p + du, p + du + v, p - du + v], wire, 0.6);
        }
        for i in 0..=nv {
            let p = o + v * (i as f32 / nv as f32);
            net.quad([p - dv, p - dv + u, p + dv + u, p + dv], wire, 0.6);
        }
    };
    for s in [-1.0f32, 1.0] {
        sheet(vec3(s * w, 0.0, -l), Vec3::Z * 2.0 * l, Vec3::Y * h, 1.25, 0.012);
        for x in [-w, gw] {
            sheet(vec3(x, 0.0, s * l), Vec3::X * (w - gw), Vec3::Y * h, 1.25, 0.012);
        }
        sheet(vec3(-gw, gh, s * l), Vec3::X * 2.0 * gw, Vec3::Y * (h - gh), 1.25, 0.012);
        // the nets of the goals are finer
        let back = s * (l + gd);
        sheet(vec3(-gw, 0.0, back), Vec3::X * 2.0 * gw, Vec3::Y * gh * 0.9, 0.5, 0.014);
        sheet(vec3(-gw, gh, s * l), Vec3::X * 2.0 * gw, vec3(0.0, -gh * 0.1, s * gd), 0.5, 0.014);
        for x in [-gw, gw] {
            sheet(vec3(x, 0.0, s * l), Vec3::Z * s * gd, Vec3::Y * gh * 0.95, 0.5, 0.014);
        }
    }
    sheet(vec3(-w, h, -l), Vec3::X * 2.0 * w, Vec3::Z * 2.0 * l, 2.5, 0.012);
    net
}

fn pasture(b: &mut Build, pens: &Pens) {
    for (p, r, k) in trodden(b.a) {
        b.spot(p, r, k);
    }
    b.mat = TIMBER;
    let at = |pen: u8, ahead: f32, across: f32| {
        let (s, c) = pen_angle(pen).sin_cos();
        vec2(ahead * s + across * c, ahead * c - across * s)
    };
    let Pens { near, far, half } = *pens;
    for p in 0..PENS {
        let col = PEN_COL[p as usize];
        // around the pasture: between this mouth and the next one
        let gap = (half / near).asin();
        let (a0, a1) = (pen_angle(p) + gap, pen_angle(p + 1) + if p + 1 == PENS { std::f32::consts::TAU } else { 0.0 } - gap);
        let n = 9;
        for i in 0..n {
            let q = |k: i32| { let a = a0 + (a1 - a0) * k as f32 / n as f32; vec2(a.sin(), a.cos()) * near };
            b.fence(q(i), q(i + 1), WOOD);
        }
        // three sides of the pen, in its colour
        let paint = Color::new(col.r * 0.7 + 0.12, col.g * 0.7 + 0.12, col.b * 0.7 + 0.12, 1.0);
        for s in [-half, half] {
            b.fence(at(p, near, s), at(p, far, s), paint);
        }
        b.fence(at(p, far, -half), at(p, far, half), paint);
        // straw floor and a shelter at the back
        let q = |a: f32, s: f32, y: f32| { let v = at(p, a, s); vec3(v.x, y, v.y) };
        b.mat = LOOSE;
        for i in 0..5 {
            for k in 0..5 {
                let (a, s) = (near + (far - near) * i as f32 / 5.0, -half + 2.0 * half * k as f32 / 5.0);
                let c = mul(STRAW, 0.72 + 0.25 * noise(i + p as i32 * 9, k));
                b.geo().quad([q(a, s, 0.04), q(a + 2.2, s, 0.04), q(a + 2.2, s + 2.0, 0.04), q(a, s + 2.0, 0.04)], c, 0.95);
            }
        }
        b.mat = TIMBER;
        let yaw = pen_angle(p);
        for s in [-half + 0.3, half - 0.3] {
            for a in [far + 0.4, far + 4.0] {
                let v = q(a, s, 1.4);
                b.geo().block(v, vec3(0.09, 1.4, 0.09), yaw, WOOD);
                b.pole(v.x, v.z, 0.14, 2.8);
            }
        }
        b.geo().quad([q(far - 0.2, -half - 0.3, 3.2), q(far - 0.2, half + 0.3, 3.2), q(far + 4.6, half + 0.3, 2.6), q(far + 4.6, -half - 0.3, 2.6)], paint, 0.75);
        b.geo().quad([q(far - 0.2, -half - 0.3, 3.05), q(far - 0.2, half + 0.3, 3.05), q(far - 0.2, half + 0.3, 3.25), q(far - 0.2, -half - 0.3, 3.25)], WHITE_LINE, 0.75);
        b.geo().quad([q(far + 4.2, -half, 0.0), q(far + 4.2, half, 0.0), q(far + 4.2, half, 2.65), q(far + 4.2, -half, 2.65)], mul(WOOD, 0.9), 0.85);
        let (v, w) = (at(p, far + 4.2, -half), at(p, far + 4.2, half));
        b.wall(v, w, 2.7);
        // two flags at the mouth show from afar whose it is
        b.mat = CLOTH;
        for s in [-half, half] {
            let v = q(near, s, 0.0);
            b.geo().tube(v, v + Vec3::Y * 6.0, 0.07, 0.05, 8, WHITE_LINE, 0.5);
            let d = q(near, s + 1.9 * s.signum(), 0.0) - v;
            b.geo().quad([v + Vec3::Y * 4.7, v + d + Vec3::Y * 4.7, v + d + Vec3::Y * 5.9, v + Vec3::Y * 5.9], col, 0.8);
            b.pole(v.x, v.z, 0.12, 6.0);
        }
    }
    // a trough and some straw, closer to the middle than anybody starts
    for i in 0..6 {
        let (p, a) = lure(i);
        let d = vec2(a.cos(), -a.sin());
        b.stones(p, 9, 6.0, rgb(0.55, 0.52, 0.47));
        b.mat = if i % 3 == 0 { CONCRETE } else { LOOSE };
        if i % 3 == 0 {
            let yaw = a + 0.4;
            b.geo().block(vec3(p.x, 0.28, p.y), vec3(1.4, 0.28, 0.42), yaw, rgb(0.50, 0.50, 0.49));
            b.geo().block(vec3(p.x, 0.55, p.y), vec3(1.28, 0.02, 0.32), yaw, rgb(0.10, 0.16, 0.18));
        } else {
            b.geo().tube(vec3(p.x - d.x * 0.6, 0.62, p.y - d.y * 0.6), vec3(p.x + d.x * 0.6, 0.62, p.y + d.y * 0.6), 0.62, 0.62, 16, mul(STRAW, 0.9), 0.95);
            b.pole(p.x, p.y, 0.7, 1.2);
        }
    }
}

/// How far the side of a ramp runs out.
fn skirt(h: f32) -> f32 {
    0.4 + h * 0.8
}

/// The track itself, its edge and what marks its corners.
fn track(b: &mut Build, c: &film::Course, dirt: bool) -> Geo {
    let (a, mut g) = (b.a, Geo { kind: if dirt { DIRT } else { ROAD }, ..Default::default() });
    let m = c.path.len();
    let half = c.half + 0.4;
    let at = |i: usize, side: f32, y: f32| {
        let p = c.path[i % m];
        vec3(p[0] + p[2].cos() * side, y, p[1] - p[2].sin() * side)
    };
    const ACROSS: usize = 9;
    for i in 0..=m {
        let h = c.ground(i as f32 * c.ds);
        let next = c.ground((i + 1) as f32 * c.ds);
        let p = c.path[i % m];
        let n = (vec3(0.0, 1.0, 0.0) + vec3(p[2].sin(), 0.0, p[2].cos()) * ((next - h) / c.ds)).normalize();
        for k in 0..ACROSS {
            let (s, y, kk) = match k {
                0 => (-half - skirt(h), -0.05, 0.75),
                8 => (half + skirt(h), -0.05, 0.75),
                _ => {
                    let u = (k as f32 - 4.0) / 3.0;
                    // (a little deeper in the middle; ruts and rubber are the shader's)
                    (u * half, h + 0.045 + if dirt { 0.05 * u.abs() } else { 0.0 }, 1.0)
                }
            };
            let v = at(i, s, y);
            let base = if dirt { rgb(0.98, 0.82, 0.62) } else { rgb(0.62, 0.62, 0.64) };
            let bend = if dirt { 0.0 } else { (p[3].abs() * 16.0).min(1.0) };
            g.vert(v, vec2(s / half, i as f32 * c.ds), worn(mul(base, kk), bend), n, if dirt { 0.92 } else { 0.72 });
        }
    }
    // the shoulders: earth and dust thrown out of the track
    if track_texture(a).is_some() {
        for s in [-1.0f32, 1.0] {
            let line: Vec<Vec2> = (0..=m / 3).map(|i| {
                let i = i * 3;
                let v = at(i, s * (half + skirt(c.ground(i as f32 * c.ds)) + 1.3), 0.0);
                vec2(v.x, v.z)
            }).collect();
            b.trail(&line, 2.4 + 0.4 * s, if dirt { 0.80 } else { 0.62 });
        }
        for i in (0..m).step_by(if dirt { 5 } else { 14 }) {
            for s in [-1.0f32, 1.0] {
                let v = at(i, s * (half + 1.7 + 1.5 * noise(i as i32, s as i32)), 0.0);
                if c.ground(i as f32 * c.ds) == 0.0 && c.nearest(v.x, v.z).1.abs() > half + 1.0 {
                    b.stones(vec2(v.x, v.z), 3, 1.1, if dirt { rgb(0.66, 0.54, 0.42) } else { rgb(0.56, 0.55, 0.52) });
                }
            }
        }
    }
    for i in 0..m {
        for k in 0..ACROSS - 1 {
            let a = (i * ACROSS + k) as u16;
            let w = ACROSS as u16;
            g.i.extend([a, a + 1, a + w + 1, a, a + w + 1, a + w]);
        }
    }
    if dirt {
        for j in &c.jumps {
            // marked edges, and straw beside the take-off
            let i = (j.s / c.ds) as usize;
            for s in [-1.0f32, 1.0] {
                let side = half + skirt(j.h) + 0.7;
                for k in [0, 6, 12] {
                    let v = at(i + k, s * side, 0.0);
                    b.geo().tube(v, v + Vec3::Y * 1.5, 0.04, 0.03, 5, WHITE_LINE, 0.5);
                    b.geo().tri([v + Vec3::Y * 1.5, v + Vec3::Y * 0.95, v + Vec3::Y * 1.22 + (at(i + k + 1, s * side, 0.0) - v)], rgb(0.92, 0.42, 0.06), 0.8);
                }
                let (p, q) = (at(i + (j.up + 2.0) as usize, s * (side + 0.5), 0.0), at(i + (j.up + j.top) as usize, s * (side + 0.5), 0.0));
                b.bales(vec2(p.x, p.z), vec2(q.x, q.z), 1);
            }
        }
    }
    // the corners: kerbs inside, a barrier outside
    let mut i = 0;
    while i < m {
        let k = c.path[i][3];
        if k.abs() < 0.03 {
            i += 1;
            continue;
        }
        let (inner, outer) = (-k.signum(), k.signum());
        if !dirt {
            for (s, wide) in [(inner, 0.75), (outer, 0.6)] {
                let col = if i / 2 % 2 == 0 { rgb(0.80, 0.10, 0.08) } else { WHITE_LINE };
                let (a, d) = (s * half, s * (half + wide));
                // it rises from the track and falls to the grass
                b.mat = KERB;
                let ridge = s * (half + wide * 0.62);
                for (a, ya, d, yd) in [(a, 0.055, ridge, 0.125), (ridge, 0.125, d, 0.03)] {
                    let (p, q, r, t) = (at(i, a, ya), at(i + 1, a, ya), at(i + 1, d, yd), at(i, d, yd));
                    b.geo().quad(if s > 0.0 { [p, t, r, q] } else { [p, q, r, t] }, col, 0.6);
                }
                b.mat = PAINTED;
            }
        }
        // pieces of 6 m, where the other parts of the track leave room
        if i % 6 == 0 && k.abs() > 0.045 {
            let side = outer * (half + 3.2);
            let (p, q) = (at(i, side, 0.0), at(i + 6, side, 0.0));
            let free = [p, q].iter().all(|v| c.nearest(v.x, v.z).1.abs() > half + 2.4);
            if free {
                if dirt { b.bales(vec2(p.x, p.z), vec2(q.x, q.z), 1) } else { b.tyres(vec2(p.x, p.z), vec2(q.x, q.z)) }
            }
        }
        i += 1;
    }
    // start and finish
    b.mat = KERB;
    let (p, q) = (at(3, -half - 1.4, 0.0), at(3, half + 1.4, 0.0));
    b.gantry(p, q, if dirt { 5.6 } else { 5.0 }, if dirt { rgb(0.90, 0.38, 0.05) } else { rgb(0.10, 0.12, 0.16) });
    for r in 0..3 {
        for k in 0..14 {
            let (s0, s1) = (-half + half * k as f32 / 7.0, -half + half * (k + 1) as f32 / 7.0);
            let y = 0.09 + if dirt { 0.05 } else { 0.0 };
            let f = |i: f32, s: f32| at(2, s, y).lerp(at(3, s, y), i);
            let (u, w) = (r as f32 * 0.6, (r + 1) as f32 * 0.6);
            b.geo().quad([f(u, s0), f(u, s1), f(w, s1), f(w, s0)], if (k + r) % 2 == 0 { WHITE_LINE } else { rgb(0.05, 0.05, 0.06) }, 0.8);
        }
    }
    if !a.dress {
        return g;
    }
    // the paddock behind the start straight
    let Field::Track(film_track) = &a.field else { return g };
    let (gx, gz, _) = film_track.grid;
    let cols = [rgb(0.80, 0.12, 0.10), rgb(0.12, 0.34, 0.72), rgb(0.93, 0.62, 0.08), rgb(0.15, 0.52, 0.28)];
    for i in 0..4 {
        let x = gx - 42.0 + i as f32 * 28.0;
        b.tent(x, gz + 22.0, 0.0, cols[i]);
        b.van(x + 8.0, gz + 23.0, if i % 2 == 0 { 0.1 } else { -0.15 }, if i % 2 == 0 { WHITE_LINE } else { mul(cols[i], 0.9) });
    }
    b.stand(vec3(gx - 64.0, 0.0, gz + 8.0), -0.45, 11.0, 7);
    b.stand(vec3(gx + 64.0, 0.0, gz + 8.0), 0.45, 11.0, 7);
    g
}

/// All of it but the ground: without a texture, the track, and what one sees
/// through.
fn build(a: &'static Arena) -> (Build, Option<Geo>, Option<Geo>) {
    let mut b = Build { a, g: Vec::new(), mat: PAINTED, soil: Geo::default(), walls: Vec::new(), poles: Vec::new() };
    let (mut road, mut net) = (None, None);
    match &a.field {
        Field::Air => meadow(&mut b),
        Field::Pitch(p) => net = Some(cage(&mut b, p)),
        Field::Pens(p) => pasture(&mut b, p),
        // a car park is its own track
        Field::Track(_) => road = a.course().map(|c| track(&mut b, c, a.game == BIKES)).filter(|_| track_texture(a).is_some()),
    }
    (b, road, net)
}

/// Half a rotor away from it a multirotor touches something.
pub fn reach(d: &Drone) -> f32 {
    if is_wing(d.class) { 0.35 } else { (QUAD_ARM + PROP_R) * DRONE_SPECS[d.class].vis_scale.max(0.6) }
}

/// Pushes it out along `n` and lets it bounce; `soft` things don't break it.
pub fn bump(d: &mut Drone, n: Vec3, deep: f32, against: Vec3, back: f32, soft: bool) {
    d.pos += n * deep;
    let into = -(d.vel - against).dot(n);
    if into <= 0.0 {
        return;
    }
    d.vel += n * into * (1.0 + back);
    if into > CRASH_GROUND_V && !soft {
        d.crash(into, n);
    } else if into > 0.5 {
        d.ev_bump = true;
        d.ev_pan = d.pan_from_normal(n);
    }
}

/// From the coordinates of an arena to those of the map.
pub fn matrix(a: &Arena) -> Mat4 {
    Mat4::from_rotation_translation(Quat::from_rotation_y(a.heading), a.at.into())
}

impl Site {
    /// For the world that was just entered; None if it is no arena.
    pub async fn load() -> Option<Site> {
        let a = HERE.get()?;
        let (b, road, net) = build(a);
        let m = matrix(a);
        let mut mats = Vec::new();
        for i in 0..MATS.len() {
            mats.push(if b.g.iter().any(|g| g.0.0 == i) || i == SOIL && !b.soil.v.is_empty() { grain(MATS[i]).await } else { None });
        }
        let make = |i: usize, g: Geo| StaticMesh::new(&g.moved(m).mesh(mats[i].clone(), MATS[i].1));
        let (people, rest): (Vec<_>, Vec<_>) = b.g.into_iter().partition(|g| g.0 == PEOPLE);
        let people = people.into_iter().map(|(i, g)| make(i.0, g)).collect();
        let mut meshes: Vec<StaticMesh> = rest.into_iter().map(|(i, g)| make(i.0, g)).collect();
        let soil = Some(b.soil).filter(|g| !g.v.is_empty()).map(|g| make(SOIL, g));
        if let (Some(road), Some(t)) = (road, track_texture(a)) {
            let t = load_ground_texture(t).await;
            meshes.push(StaticMesh::new(&road.moved(m).mesh(Some(t), 1.0)));
        }
        let net = net.map(|g| StaticMesh::new(&g.moved(m).mesh(None, 1.0)));
        Some(Site { at: a, meshes, people, soil, net, walls: b.walls, poles: b.poles })
    }

    /// Without what is only seen.
    #[cfg(test)]
    pub fn solid(a: &'static Arena) -> Site {
        let (b, ..) = build(a);
        Site { at: a, meshes: Vec::new(), people: Vec::new(), soil: None, net: None, walls: b.walls, poles: b.poles }
    }

    /// What stands there; `earth` too, once the ground is drawn.
    pub fn draw(&self, earth: bool, sees: impl Fn(Vec3, Vec3) -> bool) {
        self.meshes.iter().chain(&self.people).chain(self.soil.iter().filter(|_| earth)).for_each(|m| m.draw_visible(&sees));
    }

    /// `f` with the aircraft in the coordinates of the arena.
    pub fn inside<T>(&self, d: &mut Drone, f: impl FnOnce(&Site, &mut Drone) -> T) -> T {
        let a = self.at;
        let q = Quat::from_rotation_y(a.heading);
        let turned = a.heading != 0.0;
        d.pos = a.local(d.pos.into()).into();
        d.from = d.from.map(|(p, r)| (a.local(p.into()).into(), r));
        if turned {
            (d.vel, d.rot) = (q.conjugate() * d.vel, q.conjugate() * d.rot);
        }
        let out = f(self, d);
        d.pos = a.world(d.pos.into()).into();
        d.from = d.from.map(|(p, r)| (a.world(p.into()).into(), r));
        if turned {
            (d.vel, d.rot) = (q * d.vel, q * d.rot);
        }
        out
    }

    /// Something is within `r` of this place on the map: for the bots.
    pub fn blocks(&self, p: Vec3, r: f32) -> bool {
        let p = Vec3::from(self.at.local(p.into()));
        let q = vec2(p.x, p.z);
        let out = self.at.pitch().is_some_and(|n| p.x.abs() > n.half[0] - 0.5 || p.y > n.half[1] - 0.5 || p.z.abs() > n.half[2] - 0.5);
        let near = |w: &Wall| {
            let ab = w.b - w.a;
            (q - w.a - ab * ((q - w.a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)).length() < r
        };
        out || self.poles.iter().any(|o| p.y < o.top + r && q.distance(o.at) < o.r + r) || self.walls.iter().any(|w| p.y < w.top + r && near(w))
    }

    /// Height of a ramp here, above the ground of the map.
    pub fn ramp(&self, p: Vec3) -> f32 {
        let Some(c) = self.at.course().filter(|c| !c.jumps.is_empty() && p.y < 4.0) else { return 0.0 };
        let (s, side) = c.nearest(p.x, p.z);
        let h = c.ground(s);
        let half = c.half + 0.4;
        h * ((half + skirt(h) - side.abs()) / skirt(h)).clamp(0.0, 1.0)
    }

    /// After a step of its flight: what of the arena is in its way.
    /// `rides`: the vehicles in its coordinates.
    pub fn collide(&self, d: &mut Drone, rides: &[film::Ride]) {
        if d.crash_t <= 0.0 {
            self.inside(d, |s, d| s.hits(d, rides));
        }
    }

    fn hits(&self, d: &mut Drone, rides: &[film::Ride]) {
        let r = reach(d);
        if let Some(p) = self.at.pitch() {
            // nets on all sides, those of the goals behind their mouths
            let Pitch { half: [w, h, l], goal: [gw, gh, gd] } = *p;
            let inside = d.pos.z.abs() > l - r + 0.02 && d.pos.x.abs() < gw && d.pos.y < gh;
            let (lx, ly, lz) = if inside { (gw, gh, l + gd) } else { (w, h, l) };
            for (i, lim) in [(0, lx), (2, lz)] {
                let over = d.pos[i].abs() - (lim - r);
                if over > 0.0 {
                    let mut n = Vec3::ZERO;
                    n[i] = -d.pos[i].signum();
                    bump(d, n, over.min(60.0), Vec3::ZERO, 0.25, true);
                }
            }
            let over = d.pos.y - (ly - r);
            if over > 0.0 {
                bump(d, Vec3::NEG_Y, over, Vec3::ZERO, 0.25, true);
            }
        }
        let ramp = self.ramp(d.pos);
        if ramp > 0.0 && d.pos.y < ramp + 0.06 {
            let e = 0.4;
            let slope = |o: Vec3| (self.ramp(d.pos + o) - self.ramp(d.pos - o)) / (2.0 * e);
            let n = vec3(-slope(Vec3::X * e), 1.0, -slope(Vec3::Z * e)).normalize();
            bump(d, n, (ramp + 0.06 - d.pos.y) * n.y, Vec3::ZERO, 0.2, false);
        }
        let p = vec2(d.pos.x, d.pos.z);
        for o in &self.poles {
            if d.pos.y > o.top {
                continue;
            }
            // cones are thinner further up
            let thick = if o.r > 1.2 { o.r * (1.0 - 0.75 * d.pos.y / o.top) } else { o.r };
            let off = p - o.at;
            let deep = thick + r - off.length();
            if deep > 0.0 {
                let n = off.normalize_or(Vec2::X);
                // cloth gives way
                bump(d, vec3(n.x, 0.0, n.y), deep, Vec3::ZERO, 0.3, o.r > 1.2);
            }
        }
        let from = d.from.map(|f| vec2(f.0.x, f.0.z)).filter(|f| f.distance_squared(p) < 36.0).unwrap_or(p);
        for w in &self.walls {
            if d.pos.y > w.top + 0.05 {
                continue;
            }
            let ab = w.b - w.a;
            let u = ((p - w.a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
            let off = p - (w.a + ab * u);
            let n = vec2(-ab.y, ab.x).normalize_or(Vec2::X);
            // the side it came from
            let was = (from - w.a).dot(n);
            let now = (p - w.a).dot(n);
            let through = was * now < 0.0 && (0.001..0.999).contains(&u);
            let deep = if through { r + 0.05 + off.length() } else { r + 0.05 - off.length() };
            if deep > 0.0 {
                let n = if through { n * was.signum() } else { off.normalize_or(n) };
                // from above it lands on it
                if w.top - d.pos.y < 0.25 && d.vel.y < 0.0 {
                    bump(d, Vec3::Y, w.top + 0.06 - d.pos.y, Vec3::ZERO, 0.2, false);
                } else {
                    bump(d, vec3(n.x, 0.0, n.y), deep, Vec3::ZERO, 0.3, false);
                }
            }
        }
        for ride in rides {
            let c = Vec3::from(ride.pos);
            if c.distance_squared(d.pos) > 25.0 {
                continue;
            }
            let (half, up) = if self.at.game == DRIFT { (vec3(0.93, 0.62, 2.2), 0.68) } else { (vec3(0.28, 0.85, 0.95), 1.0) };
            let q = Quat::from_rotation_y(ride.yaw + ride.slide);
            let l = q.conjugate() * (d.pos - c - Vec3::Y * up);
            let over = half + r - l.abs();
            if over.min_element() > 0.0 {
                let mut n = Vec3::ZERO;
                let i = if over.x <= over.y && over.x <= over.z { 0 } else if over.y <= over.z { 1 } else { 2 };
                n[i] = if l[i] < 0.0 { -1.0 } else { 1.0 };
                let v = vec3(-ride.yaw.sin(), 0.0, -ride.yaw.cos()) * ride.speed;
                bump(d, q * n, over[i], v, 0.3, false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arenas_have_free_starts_and_a_level_middle() {
        for at in &ARENAS {
            let game = at.name;
            assert!(enter(at.name) == at.map && active() != at.on_map);
            if at.on_map {
                continue;
            }
            assert!((0..360).all(|a| level(LEVEL_R * (a as f32).sin(), LEVEL_R * (a as f32).cos(), 40.0) == 0.0));
            assert_eq!(level(500.0, 0.0, 40.0), 40.0);
            let a = Site::solid(at);
            for side in 0..8 {
                for k in 0..32 {
                    let (x, z, _) = at.start(side, k);
                    let mut d = Drone::new();
                    d.pos = vec3(x, 0.3, z);
                    a.collide(&mut d, &[]);
                    assert!(d.pos.distance(vec3(x, 0.3, z)) < 0.01, "{game} {side} {k}: {x} {z}");
                    assert!(x.hypot(z) < at.r, "{game} {k}");
                }
            }
            let (b, road, net) = build(at);
            let n: usize = b.g.iter().map(|g| g.1.v.len()).sum();
            println!("{}: {n} vertices, soil {}, road {:?}, net {:?}, {} walls, {} poles", game, b.soil.v.len(), road.map(|g| g.v.len()), net.map(|g| g.v.len()), a.walls.len(), a.poles.len());
            assert!(n < 160_000, "{game}");
            assert!(b.g.iter().all(|g| g.1.v.len() < 65_000) && b.soil.v.len() < 65_000);
        }
        enter("Paris");
        assert!(!active() && level(0.0, 0.0, 7.0) == 7.0 && !taken(Vec3::ZERO, 1.0) && !bare(0.0, 0.0));
    }

    #[test]
    fn walls_hold_and_ramps_carry() {
        // through a fence, into the net, onto a ramp
        let a = Site::solid(of_game(GOATS, 0));
        let w = a.walls[0];
        let mid = (w.a + w.b) * 0.5;
        let dir = mid.normalize();
        for v in [3.0f32, 20.0] {
            let mut d = Drone::new();
            let p = mid - dir * 1.0;
            (d.pos, d.vel) = (vec3(p.x, 0.6, p.y), vec3(dir.x, 0.0, dir.y) * v);
            for _ in 0..60 {
                d.from = Some((d.pos, 0.0));
                d.pos += d.vel / 60.0;
                a.collide(&mut d, &[]);
            }
            assert!(vec2(d.pos.x, d.pos.z).length() < mid.length(), "{v}");
            assert_eq!(d.crash_t > 0.0, v > 5.0);
        }
        let a = Site::solid(of_game(BALL, 0));
        let Pitch { half: hf, goal } = *a.at.pitch().unwrap();
        let mut d = Drone::new();
        (d.pos, d.vel) = (vec3(0.0, 15.0, -40.0), vec3(3.0, 0.0, -30.0));
        for _ in 0..200 {
            d.pos += d.vel / 60.0;
            a.collide(&mut d, &[]);
            assert!(d.pos.z.abs() < hf[2] && d.pos.x.abs() < hf[0]);
        }
        assert!(d.crash_t <= 0.0);
        (d.pos, d.vel) = (vec3(0.0, 2.0, -40.0), vec3(0.0, 0.0, -10.0));
        for _ in 0..120 {
            d.pos += d.vel / 60.0;
            a.collide(&mut d, &[]);
        }
        assert!(d.pos.z.abs() < hf[2] + goal[2]);
        let a = Site::solid(of_game(BIKES, 0));
        let c = a.at.course().unwrap();
        let j = c.jumps[0];
        let top = c.path[((j.s + j.up + 2.0) / c.ds) as usize];
        assert!((a.ramp(vec3(top[0], 1.0, top[1])) - j.h).abs() < 0.05);
        let mut d = Drone::new();
        (d.pos, d.vel) = (vec3(top[0], j.h - 0.5, top[1]), vec3(0.0, -2.0, 0.0));
        a.collide(&mut d, &[]);
        assert!(d.pos.y > j.h && d.vel.y > 0.0 && d.crash_t <= 0.0);
    }
}
