//! The modern look: scanned materials with normals and roughness, a picture
//! of the sun's shadows, the open sky worked out for every corner, plants cut
//! out of scans. Shared by all maps that are made this way; the materials are
//! in assets/look/ (sources: docs/LOOK.md).
use super::*;
use ::core::future::Future;
#[cfg(target_arch = "wasm32")]
use crate::platform::std;

#[cfg(test)]
pub mod check;
pub mod house;
pub mod kit;
pub mod parts;
pub mod shade;

use kit::{Kit, Mat, MATS};
use shade::Sky;

/// What a map hands over to be drawn.
pub struct Scene {
    pub kit: Kit,
    pub ground: Ground,
    /// where shadows of the sun are sharp: low and high corner
    pub sharp: (Vec3, Vec3),
    /// name of its files in data/places
    pub light: &'static str,
    pub style: &'static Style,
    /// what grows on a square of ground (low corner, side); made when one comes close
    pub grass: Option<Grow>,
}

pub type Grow = Box<dyn Fn(&mut Kit, &Ground, Vec2, f32) + Send + Sync>;

/// What a map is made of.
pub struct Style {
    /// the material under all others, and the second ones by `GRASS`, `GRAVEL`,
    /// `ASPHALT` and `CLIFF`: name of the picture, how many times a metre it
    /// repeats, mean brightness
    pub dirt: (&'static str, f32, f32),
    pub pairs: [(&'static str, f32, f32); 4],
    /// the sheet of plants
    pub plants: &'static str,
    /// other pictures for some materials
    pub swap: &'static [(Mat, Drawn)],
}

/// Stone, dirt and meadows, leaf trees.
pub const YARD: Style = Style {
    dirt: ("dirt", 0.40, 0.0853),
    pairs: [("grass", 0.45, 0.193), ("gravel", 0.62, 0.0584), ("asphalt", 0.40, 0.206), ("rock", 0.0, 0.150)],
    plants: "plants",
    swap: &[],
};
/// The same with firs.
pub const ALPS: Style = Style { plants: "plants_alp", ..YARD };

/// First column and row, how many cells, and the heights of all corners.
pub struct Lid {
    pub from: (usize, usize),
    pub size: (usize, usize),
    pub h: Vec<f32>,
}

impl Lid {
    pub fn corner(&self, g: &Ground, i: usize, j: usize) -> Vec3 {
        Vec3::new(g.lo.x + (self.from.0 + i) as f32 * g.cell, self.h[j * (self.size.0 + 1) + i], g.lo.y + (self.from.1 + j) as f32 * g.cell)
    }

    pub fn tris(&self, g: &Ground) -> Vec<[Vec3; 3]> {
        (0..self.size.0 * self.size.1).flat_map(|k| {
            let (i, j) = (k % self.size.0, k / self.size.0);
            let c = |a: usize, b: usize| self.corner(g, i + a, j + b);
            [[c(0, 0), c(0, 1), c(1, 0)], [c(1, 0), c(0, 1), c(1, 1)]]
        }).collect()
    }

    pub fn at(&self, g: &Ground, x: f32, z: f32) -> Option<f32> {
        let (u, w) = ((x - g.lo.x) / g.cell - self.from.0 as f32, (z - g.lo.y) / g.cell - self.from.1 as f32);
        (u >= 0.0 && w >= 0.0 && u <= self.size.0 as f32 && w <= self.size.1 as f32).then(|| {
            let (i, j) = ((u as usize).min(self.size.0 - 1), (w as usize).min(self.size.1 - 1));
            let c = |a: usize, b: usize| self.corner(g, i + a, j + b).y;
            let (u, w) = (u - i as f32, w - j as f32);
            (c(0, 0) * (1.0 - u) + c(1, 0) * u) * (1.0 - w) + (c(0, 1) * (1.0 - u) + c(1, 1) * u) * w
        })
    }
}

/// A square of ground, and the coarser one around it.
pub struct Ground {
    /// low corner, how many cells along a side and their size
    pub lo: Vec2,
    pub n: usize,
    pub cell: f32,
    pub h: Vec<f32>,
    /// for every corner of it: the second material (see `PAIRS`) and its share, and how wet it is
    pub kind: Vec<(u8, u8, u8)>,
    /// picture of the colours, as many dots along a side
    pub air: Vec<u8>,
    pub air_n: usize,
    pub under: Option<Box<Ground>>,
    /// ground above something dug under it
    pub lids: Vec<Lid>,
    /// the land outside the map
    pub wide: Vec<(Vec<Vertex>, Vec<[u32; 3]>)>,
    pub wide_air: (usize, Vec<u8>),
}

/// The second materials over dirt.
pub const GRASS: u8 = 0;
pub const GRAVEL: u8 = 1;
pub const ASPHALT: u8 = 2;
pub const CLIFF: u8 = 3;
impl Ground {
    /// The finest square with this place in it.
    pub fn of(&self, x: f32, z: f32) -> &Ground {
        let l = self.n as f32 * self.cell;
        match &self.under {
            Some(u) if x < self.lo.x || z < self.lo.y || x > self.lo.x + l || z > self.lo.y + l => u.of(x, z),
            _ => self,
        }
    }

    /// All squares, the finest first.
    pub fn all(&self) -> Vec<&Ground> {
        std::iter::once(self).chain(self.under.iter().flat_map(|u| u.all())).collect()
    }

    /// The corner before this place, as a number and as column and row.
    pub fn index(&self, x: f32, z: f32) -> (usize, usize, usize) {
        let f = |v: f32| ((v / self.cell).max(0.0) as usize).min(self.n - 1);
        let (i, j) = (f(x - self.lo.x), f(z - self.lo.y));
        (j * (self.n + 1) + i, i, j)
    }

    /// The colour from the air, 0..255.
    pub fn colour(&self, x: f32, z: f32) -> [f32; 3] {
        let g = self.of(x, z);
        let k = g.air_n as f32 / (g.n as f32 * g.cell);
        let f = |v: f32| ((v * k).max(0.0) as usize).min(g.air_n - 1);
        let a = (f(z - g.lo.y) * g.air_n + f(x - g.lo.x)) * 4;
        [0, 1, 2].map(|c| g.air[a + c] as f32)
    }

    pub fn at(&self, x: f32, z: f32) -> f32 {
        let g = self.of(x, z);
        if !std::ptr::eq(g, self) {
            return g.at(x, z);
        }
        let (u, w) = (((x - self.lo.x) / self.cell).clamp(0.0, self.n as f32 - 0.001), ((z - self.lo.y) / self.cell).clamp(0.0, self.n as f32 - 0.001));
        let (i, j) = (u as usize, w as usize);
        let (u, w) = (u - i as f32, w - j as f32);
        let q = |i: usize, j: usize| self.h[j * (self.n + 1) + i];
        if u + w <= 1.0 { q(i, j) + (q(i + 1, j) - q(i, j)) * u + (q(i, j + 1) - q(i, j)) * w } else { q(i + 1, j + 1) + (q(i, j + 1) - q(i + 1, j + 1)) * (1.0 - u) + (q(i + 1, j) - q(i + 1, j + 1)) * (1.0 - w) }
    }

    pub fn slope(&self, x: f32, z: f32) -> Vec3 {
        let g = self.of(x, z);
        let (_, i, j) = g.index(x, z);
        g.normal(i, j, 1)
    }

    fn corner(&self, i: usize, j: usize) -> Vec3 {
        Vec3::new(self.lo.x + i as f32 * self.cell, self.h[j * (self.n + 1) + i], self.lo.y + j as f32 * self.cell)
    }

    pub fn normal(&self, i: usize, j: usize, e: usize) -> Vec3 {
        let g = |a: usize, b: usize| self.h[b.min(self.n) * (self.n + 1) + a.min(self.n)];
        let (a, b) = ((i.saturating_sub(e), (i + e).min(self.n)), (j.saturating_sub(e), (j + e).min(self.n)));
        Vec3::new((g(a.0, j) - g(a.1, j)) / ((a.1 - a.0) as f32 * self.cell), 1.0, (g(i, b.0) - g(i, b.1)) / ((b.1 - b.0) as f32 * self.cell)).normalize()
    }
}

/// The picture of the sun's shadows for one that asks point by point.
struct SunAt {
    axes: [Vec4; 4],
    size: f32,
    z: Vec<[u8; 2]>,
}

impl SunAt {
    fn at(&self, p: Vec3) -> f32 {
        let (axes, size) = (&self.axes, self.size);
        let q = p.extend(1.0);
        let (mut x, mut y, mut z) = (q.dot(axes[0]), q.dot(axes[1]), q.dot(axes[2]) + 0.35);
        let out = |x: f32, y: f32| x < 2.0 || y < 2.0 || x > size - 3.0 || y > size - 3.0;
        if out(x, y) {
            let f = axes[3];
            (x, y, z) = ((x - axes[0].w) * f.x + f.y, (y - axes[1].w) * f.x + f.z, (z - axes[2].w) * shade::DEEP + f.w + 0.2);
            if out(x, y) {
                return 1.0;
            }
            y += size;
        }
        [(0, 0), (1, 0), (0, 1), (1, 1)].iter().filter(|o| {
            let b = self.z[(y as usize + o.1) * size as usize + x as usize + o.0];
            z >= b[0] as f32 + b[1] as f32 / 255.0
        }).count() as f32 * 0.25
    }
}

/// Numbers need no careful hashing.
#[derive(Default)]
struct Fast(u64);

impl std::hash::Hasher for Fast {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, b: &[u8]) {
        b.iter().for_each(|b| self.write_u32(*b as u32));
    }
    fn write_u32(&mut self, n: u32) {
        self.0 = (self.0 ^ n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(29);
    }
}

type Quick = std::hash::BuildHasherDefault<Fast>;

/// How many large trees, and bushes, there are to choose from.
const TREES: usize = 7;
const BUSHES: usize = 3;
/// and firs, small and large ones
const FIRS: usize = 5;
/// their height
const TALL: [f32; 3] = [14.0, 3.0, 18.0];

/// Which kind of `TALL` the tree with this number is.
fn kind_of(which: usize) -> usize {
    if which >= TREES + BUSHES { 2 } else { (which >= TREES) as usize }
}

struct Piece {
    mesh: StaticMesh,
    lo: Vec3,
    hi: Vec3,
    near: f32,
    far: f32,
    /// which of `Look::mats`
    mat: usize,
    /// which square of ground
    square: usize,
    /// the box `near` and `far` go by
    by: (Vec3, Vec3),
}

struct Look {
    mats: Vec<Option<Material>>,
    parts: Vec<Piece>,
    /// the pictures; the materials don't keep them alive
    _keep: Vec<Texture2D>,
    sun: Vec3,
    want: Quality,
    axes: [Vec4; 4],
    size: f32,
    /// trees to draw one by one: leaves and bark, `TREES` large ones, then bushes
    stock: Vec<[StaticMesh; 2]>,
    /// squares of woods, and every tree: where it goes, which it is, its sun
    woods: Vec<(Vec3, Vec3, Vec<(Mat4, usize, f32)>)>,
    leaves: Texture2D,
    stones: Texture2D,
    shade: SunAt,
    /// grass by squares, made as one comes by
    turf: std::collections::HashMap<(i32, i32), Option<([StaticMesh; 3], Vec3, Vec3)>>,
    /// place of each square of ground, and which part of their picture it has
    squares: Vec<Vec4>,
}

thread_local! {
    static SCENE: std::cell::RefCell<Option<(Scene, Option<Look>)>> = const { std::cell::RefCell::new(None) };
}

/// Pictures of this quality.
fn dir() -> &'static str {
    if LOW.with(|l| l.get()) { "assets/look/low" } else { "assets/look" }
}

thread_local! {
    static LOW: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// what the settings ask for
    static WANT: std::cell::Cell<usize> = const { std::cell::Cell::new(2) };
}

/// Light and materials for a graphics preset: 0 with small pictures, plain
/// shadows and shorter reach, from 1 on glass, metal and water mirror what
/// stands around, from 3 on shadows get softer the further they fall. A
/// browser keeps to the simple light.
pub fn set_quality(preset: usize) {
    WANT.with(|w| w.set(preset));
}

/// The three kinds there are.
fn wanted() -> Quality {
    match WANT.with(|w| w.get()) {
        0 => Quality::Low,
        1.. if cfg!(target_arch = "wasm32") => Quality::Plain,
        1 | 2 => Quality::Rich,
        _ => Quality::Best,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Quality {
    Low,
    Plain,
    Rich,
    Best,
}

/// What a browser has to fetch before `enter`.
#[cfg(target_arch = "wasm32")]
pub fn files(name: &str, style: &Style) -> Vec<String> {
    let dir = if wanted() == Quality::Low { "assets/look/low" } else { "assets/look" };
    // (what is not built with is not there; reading it again shows a grey picture)
    let names = pictures(style, |_| true);
    let mut f: Vec<String> = names.iter().map(|n| format!("{dir}/{n}.jpg")).collect();
    f.push("assets/look/props.bin".into());
    f.extend([".hgt", "_wide.hgt", "_far.hgt", ".json", ".jpg", "_wide.jpg", "_land.hgt", "_land.jpg", ".sky", "_light.jpg"].map(|e| format!("data/places/{name}{e}")));
    f
}

fn picture(dir: &str, name: &str) -> Image {
    // (a browser may only have those of the other quality)
    let read = [dir, "assets/look", "assets/look/low"].iter().find_map(|d| std::fs::read(format!("{d}/{name}.jpg")).ok()).and_then(|b| jpeg::decode(&b));
    let Some((w, h, bytes)) = read else {
        eprintln!("look: no picture {name}");
        return Image::gen_image_color(4, 4, GRAY);
    };
    Image { bytes, width: w as u16, height: h as u16 }
}

fn upload(img: &Image, repeat: bool) -> Texture2D {
    let t = Texture2D::from_image(img);
    if repeat {
        set_repeat(&t);
    }
    t.set_trilinear_mipmaps();
    set_anisotropy(&t, if LOW.with(|l| l.get()) { 2 } else { 8 });
    t
}

fn shader(set: &str) -> String {
    let set: String = set.split(';').map(|d| format!("#define {}\n", d.trim())).collect();
    include_str!("look/fs.glsl").replacen("#version 100\n", &format!("#version 100\n{set}"), 1)
}

/// How each material is drawn: switches of the shader, colour, normals, and
/// its numbers (so few programs do for all): scale, mean, streaks, where they
/// run; dust, bumps, reflections.
pub type Drawn = (&'static str, &'static str, &'static str, [f32; 8]);
const DRAWN: [Drawn; MATS] = [
    ("SOLID", "concrete_c", "concrete_n", [0.33, 0.60, 0.8, 0.86, 1.0, 0.9, 0.6, 0.0]),
    ("SOLID", "sheet_c", "sheet_n", [0.42, 0.667, 0.7, 0.355, 0.8, 1.0, 1.2, 0.0]),
    ("SOLID;METAL", "metal_c", "metal_n", [0.7, 1.0, 0.0, 1.0, 0.0, 0.8, 1.2, 0.0]),
    ("SOLID", "dirt_c", "dirt_n", [0.9, 0.28, 0.0, 1.0, 0.7, 0.5, 0.7, 0.0]),
    ("GLASS", "metal_c", "metal_n", [1.0, 1.0, 0.0, 1.0, 0.0, 0.0, 9.0, 0.0]),
    ("SOLID", "gravel_c", "gravel_n", [0.62, 0.237, 0.0, 1.0, 0.0, 1.3, 0.6, 0.0]),
    ("SOLID", "rock_c", "rock_n", [0.55, 0.384, 0.0, 1.0, 0.5, 1.2, 0.5, 0.0]),
    ("PROPS", "props_c", "props_n", [1.0, 1.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0]),
    ("PLANTS", "plants", "", [0.0; 8]),
    ("SOLID", "stone_c", "stone_n", [0.36, 0.45, 0.75, 0.60, 0.75, 1.8, 0.4, 0.0]),
    ("SOLID", "wood_c", "wood_n", [0.52, 0.588, 0.5, 0.70, 0.45, 1.5, 0.4, 0.0]),
    ("SOLID;TURN", "wood_c", "wood_n", [0.52, 0.588, 0.35, 0.70, 0.45, 1.5, 0.4, 0.0]),
    ("SOLID", "shingle_c", "shingle_n", [0.42, 0.44, 0.0, 1.0, 0.0, 1.8, 0.4, 0.0]),
    ("SOLID", "plaster_c", "plaster_n", [0.45, 0.586, 0.20, 0.83, 0.85, 1.6, 0.4, 0.0]),
    ("SOLID", "brick_c", "brick_n", [0.45, 0.45, 0.5, 0.70, 0.35, 1.4, 0.4, 0.0]),
];

/// The materials of a map.
fn drawn(style: &Style) -> [Drawn; MATS] {
    let mut d = DRAWN;
    for (m, q) in style.swap {
        d[*m as usize] = *q;
    }
    d
}

/// Names of all pictures that are needed for the materials in use.
fn pictures(style: &Style, used: impl Fn(usize) -> bool) -> std::collections::BTreeSet<String> {
    let of = |n: &str| [format!("{n}_c"), format!("{n}_n")];
    let mut names: std::collections::BTreeSet<String> = drawn(style).iter().enumerate().filter(|d| used(d.0)).flat_map(|(_, d)| [d.1.to_string(), d.2.to_string()]).filter(|n| !n.is_empty() && n != "plants").collect();
    names.extend(style.pairs.iter().chain([&style.dirt]).flat_map(|p| of(p.0)));
    names.extend([format!("{}_c", style.plants), format!("{}_a", style.plants)]);
    names
}

/// Another map is flown: nothing of this one is kept.
pub fn leave() {
    SCENE.with(|s| s.borrow_mut().take());
}

/// Take in what a map made.
pub fn enter(scene: Scene) {
    for (i, r) in scene.kit.reach.iter().enumerate() {
        let n = |m: bool| scene.kit.t.iter().filter(|t| t.reach as usize == i && (t.mat == Mat::Plants) == m).count();
        eprintln!("look: {:?} m: {} built, {} plants", (r.0, r.1), n(false), n(true));
    }
    eprintln!("look: {} corners, {} triangles, {} things", scene.kit.v.len(), scene.kit.t.len(), scene.kit.things.len());
    SCENE.with(|s| *s.borrow_mut() = Some((scene, None)));
}

/// A frame with nothing but a progress bar, `done` 0..1.
pub fn loading(title: &str, done: f32) {
    set_default_camera();
    clear_background(Color::new(0.03, 0.035, 0.05, 1.0));
    let (w, h) = (screen_width(), screen_height());
    let tw = measure_text(title, None, 32, 1.0).width;
    draw_text(title, (w - tw) * 0.5, h * 0.5 - 24.0, 32.0, WHITE);
    let bw = (w * 0.5).min(420.0);
    draw_rectangle((w - bw) * 0.5, h * 0.5, bw, 6.0, Color::new(1.0, 1.0, 1.0, 0.15));
    draw_rectangle((w - bw) * 0.5, h * 0.5, bw * done.min(1.0), 6.0, Color::new(0.95, 0.42, 0.10, 1.0));
}

/// When the bar was drawn last.
type Bar = std::time::Instant;

/// Moves the bar if it stood still for a while; a map that is there at once shows none.
async fn step(show: &mut Option<Bar>, done: f32) {
    if let Some(last) = show.as_mut().filter(|t| t.elapsed().as_millis() > 150) {
        loading("LOADING WORLD", done);
        next_frame().await;
        *last = std::time::Instant::now();
    }
}

fn cores() -> usize {
    if cfg!(target_arch = "wasm32") { 1 } else { std::thread::available_parallelism().map_or(1, |n| n.get()).min(12) }
}

/// Get the map that was entered ready to be drawn, behind a progress bar.
pub async fn prepare(sun: Vec3) {
    let want = wanted();
    let Some((scene, was)) = SCENE.with(|s| s.borrow_mut().take()) else { return };
    let look = match was {
        Some(k) if k.sun == sun && k.want == want => k,
        _ => Look::new(&scene, sun, want, Some(std::time::Instant::now())).await,
    };
    SCENE.with(|s| *s.borrow_mut() = Some((scene, Some(look))));
}

impl Look {
    /// `show` has a frame with a progress bar drawn now and then.
    async fn new(s: &Scene, sun: Vec3, want: Quality, mut show: Option<Bar>) -> Look {
        use macroquad::miniquad::{Comparison, CullFace, PipelineParams, UniformType};
        let low = want == Quality::Low;
        LOW.with(|l| l.set(low));
        let t0 = std::time::Instant::now();
        let sky = Sky::new(s);
        // the sun's picture in strips, and all others: each core takes the next one
        enum Job {
            Sun(usize),
            Read(String),
        }
        enum Done {
            Sun(shade::Strip),
            Read(String, Image),
        }
        let side = if low { 1024 } else { 2048 };
        let cut = cores().div_ceil(2).min(8);
        let mut used = [false; MATS];
        s.kit.t.iter().for_each(|t| used[t.mat as usize] = true);
        // (trees close by, and grass)
        (used[Mat::Rubber as usize], used[Mat::Plants as usize]) = (true, true);
        used[Mat::Rock as usize] |= s.grass.is_some();
        let style = s.style;
        let mut names = pictures(style, |m| used[m]);
        names.extend((want as u8 > 1).then(|| "env".to_string()));
        let jobs: Vec<Job> = (0..2 * cut).map(Job::Sun).chain(names.into_iter().map(Job::Read)).collect();
        let dir = dir();
        let (mut strips, mut pictures) = (Vec::new(), std::collections::HashMap::new());
        step(&mut show, 0.35).await;
        // (some at a time, for the bar to move)
        let some = if show.is_none() { jobs.len() } else { cores().max(2 * cut) };
        for (k, some) in jobs.chunks(some).enumerate() {
            for d in places::spread(some, |j| match j {
                Job::Sun(k) => Done::Sun(sky.strip(sun, s.sharp, side, (*k, cut))),
                Job::Read(n) => Done::Read(n.clone(), picture(dir, n)),
            }) {
                match d {
                    Done::Sun(s) => strips.push(s),
                    Done::Read(n, i) => {
                        pictures.insert(n, i);
                    }
                }
            }
            step(&mut show, 0.4 + 0.25 * k as f32 / (jobs.len() / some.len()) as f32).await;
        }
        let (img, axes) = shade::picture_of(strips, side);
        let open = shade::Open::load(s.light, s.sharp);
        eprintln!("look: light {:.2} s", t0.elapsed().as_secs_f32());
        let size = img.width as f32;
        let mut keep: Vec<Texture2D> = Vec::new();
        // some are put together from two
        let two: Vec<String> = std::iter::once("plants".to_string()).chain(style.pairs.iter().chain([&style.dirt]).map(|p| format!("{}_all", p.0))).collect();
        let read = |n: &str| pictures.get(n).cloned().unwrap_or_else(|| picture(dir, n));
        let made = places::spread(&two, |n| {
            let of = n.strip_suffix("_all");
            let (mut c, m) = of.map_or_else(|| (read(&format!("{}_c", style.plants)), read(&format!("{}_a", style.plants))), |n| (read(&format!("{n}_c")), read(&format!("{n}_n"))));
            for (c, m) in c.bytes.chunks_exact_mut(4).zip(m.bytes.chunks_exact(4)) {
                if of.is_none() {
                    c[3] = m[0];
                } else {
                    // brightness, normal and roughness in one: a look at each dot instead of two
                    let l = [0, 1, 2].map(|k| c[k] as f32).iter().zip([0.30, 0.55, 0.15]).map(|(c, w)| c * c * w).sum::<f32>().sqrt();
                    c.copy_from_slice(&[l as u8, m[0], m[1], m[2]]);
                }
            }
            c
        });
        pictures.extend(two.into_iter().zip(made));
        let picture = |n: &str| pictures.get(n).cloned().unwrap_or_else(|| picture(dir, n));
        let mut named: std::collections::HashMap<String, Texture2D> = Default::default();
        let mut get = |n: &str, keep: &mut Vec<Texture2D>| {
            named
                .entry(n.to_string())
                .or_insert_with(|| {
                    let img = picture(n);
                    let t = upload(&img, !n.starts_with("p"));
                    if n == "plants" || low {
                        // nobody sees the steps between its sizes, and leaves cover each other many times
                        use macroquad::miniquad::MipmapFilterMode;
                        unsafe { get_internal_gl() }.quad_context.texture_set_filter(t.raw_miniquad_id(), FilterMode::Linear, MipmapFilterMode::Nearest);
                    }
                    keep.push(t.clone());
                    t
                })
                .clone()
        };
        step(&mut show, 0.68).await;
        let shade = Texture2D::from_image(&img);
        shade.set_filter(FilterMode::Nearest);
        keep.push(shade.clone());
        let vs = FOG_VS.replace("varying lowp", "varying highp");
        // the sun at a point, for what is lit corner by corner
        let shade_at = SunAt { axes, size, z: img.bytes.chunks_exact(4).map(|b| [b[0], b[1]]).collect() };
        drop(img);
        let lit = |p: Vec3| shade_at.at(p);
        // what glass and water mirror
        let rich = matches!(want, Quality::Rich | Quality::Best);
        let env = rich.then(|| {
            let t = Texture2D::from_image(&picture("env"));
            keep.push(t.clone());
            t
        });
        let make = |set: &str, tex: &[(&str, Texture2D)], extra: &[(&str, Vec4)]| {
            let mut tex = tex.to_vec();
            tex.extend(env.iter().filter(|_| !set.contains("PLANTS")).map(|t| ("Env", t.clone())));
            let names = ["CamPos", "SunDir", "SunColor", "FogColor"];
            let mut uniforms: Vec<UniformDesc> = names.iter().map(|n| UniformDesc::new(n, UniformType::Float3)).collect();
            uniforms.push(UniformDesc::new("FogRange", UniformType::Float2));
            uniforms.extend(["SunS", "SunT", "SunD", "SunF", "Cfg"].iter().map(|n| UniformDesc::new(n, UniformType::Float4)));
            uniforms.extend(extra.iter().map(|e| UniformDesc::new(e.0, UniformType::Float4)));
            let params = MaterialParams {
                pipeline_params: PipelineParams { depth_write: true, depth_test: Comparison::LessOrEqual, cull_face: if set.starts_with("PLANTS") { CullFace::Nothing } else { CullFace::Back }, ..Default::default() },
                uniforms,
                textures: tex.iter().map(|t| t.0.to_string()).collect(),
                ..Default::default()
            };
            let set = shader(&format!("{}{set}", match want { Quality::Low => "LOW;", Quality::Plain => "", Quality::Rich => "RICH;", Quality::Best => "RICH;SOFT;" }));
            let source = if set.contains("PLANTS") { ShaderSource::Glsl { vertex: include_str!("look/plants_vs.glsl"), fragment: include_str!("look/plants_fs.glsl") } } else { ShaderSource::Glsl { vertex: &vs, fragment: &set } };
            let m = load_material(source, params).map_err(|e| eprintln!("look: material failed ({e:?})")).ok()?;
            for (n, t) in &tex {
                m.set_texture(n, t.clone());
            }
            for (n, v) in extra {
                m.set_uniform(n, *v);
            }
            Some(m)
        };
        let mut mats = Vec::new();
        let mut tex_of = Vec::new();
        let nums = |p: [f32; 8]| [("P1", Vec4::new(p[0], p[1], p[2], p[3])), ("P2", Vec4::new(p[4], p[5], p[6], p[7]))];
        for (i, (set, c, n, p)) in drawn(style).into_iter().enumerate() {
            if !used[i] {
                mats.push(None);
                tex_of.push(Texture2D::empty());
                continue;
            }
            let tex = if n.is_empty() { Vec::new() } else { vec![("Shade", shade.clone()), ("Nrm", get(n, &mut keep))] };
            let p = nums(p);
            step(&mut show, 0.72).await;
            mats.push(make(set, &tex, if n.is_empty() { &[("Wood", Vec4::ZERO)] } else { &p }));
            tex_of.push(get(c, &mut keep));
        }
        // the squares' pictures beside each other in one, as a material keeps
        // one texture for the whole frame
        let all = s.ground.all();
        let (count, side) = (all.len(), all[0].air_n);
        // (how much sky each dot sees is stored below each other)
        let soft = std::fs::read(format!("data/places/{}_light.jpg", s.light)).ok().and_then(|b| jpeg::decode(&b)).map_or_else(Vec::new, |p| p.2);
        let mut bytes = Vec::with_capacity(side * side * count * 4);
        for k in 0..side * count {
            let row = k / count * side * 4;
            let sky = soft.get(k % count * side * side * 4 + row..).unwrap_or_default();
            bytes.extend(all[k % count].air[row..][..side * 4].chunks_exact(4).enumerate().flat_map(|(x, c)| [c[0], c[1], c[2], sky.get(x * 4).copied().unwrap_or(200)]));
        }
        let air = upload(&Image { bytes, width: (side * count) as u16, height: side as u16 }, false);
        keep.push(air.clone());
        let squares: Vec<Vec4> = all.iter().enumerate().map(|(i, g)| Vec4::new(g.lo.x, g.lo.y, g.n as f32 * g.cell, i as f32)).collect();
        let area = squares[0];
        let dirt = format!("{}_all", style.dirt.0);
        for (k, (b, scale, mean)) in style.pairs.iter().enumerate() {
            let tex = [("Shade", shade.clone()), ("Map", air.clone()), ("TexB", get(&format!("{b}_all"), &mut keep))];
            // (hue of the scan, turf; -, bumps, reflections)
            let (set, p) = match k as u8 {
                CLIFF => ("GROUND;CLIFF", [1.144, 0.967, 0.835, 0.0, 0.0, 1.1, 0.5, 0.0]),
                GRASS => ("GROUND", [1.106, 0.994, 0.809, 1.0, 0.0, 1.0, 0.3, 0.0]),
                _ => ("GROUND", [1.010, 1.002, 0.971, 0.0, 0.0, 1.0, 0.6, 0.0]),
            };
            let [p1, p2] = nums(p);
            let mean = [("Area", area), ("Mean", Vec4::new(style.dirt.2, *mean, style.dirt.1, *scale)), p1, p2];
            // both materials; only the second; far off; with puddles
            for more in ["DRY;", "DRY;ONE;", "FLAT;", if low { "FLAT;WET;" } else { "" }] {
                step(&mut show, 0.8).await;
                mats.push(make(&format!("{more}{set}"), &tex, &mean));
                tex_of.push(get(&dirt, &mut keep));
            }
        }
        // the first one alone
        let tex = [("Shade", shade.clone()), ("Map", air.clone()), ("TexB", get(&dirt, &mut keep))];
        for more in ["DRY;ONE;ONLYDIRT;", "FLAT;ONLYDIRT;"] {
            let [p1, p2] = nums([1.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.6, 0.0]);
            mats.push(make(&format!("{more}GROUND"), &tex, &[("Area", area), ("Mean", Vec4::new(style.dirt.2, style.dirt.2, style.dirt.1, style.dirt.1)), p1, p2]));
            tex_of.push(get(&dirt, &mut keep));
        }
        let (n, bytes) = &s.ground.wide_air;
        let wide = upload(&Image { bytes: bytes.clone(), width: *n as u16, height: *n as u16 }, false);
        keep.push(wide.clone());
        let tex = [("Shade", shade.clone()), ("TexB", get(&format!("{}_all", style.pairs[CLIFF as usize].0), &mut keep))];
        mats.push(make("FLAT;FARGROUND", &tex, &nums([1.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0])));
        tex_of.push(wide);
        let mut parts = Vec::new();
        // what stands in for each other goes by the same box: kind, x, z
        let mut cells: std::collections::HashMap<(u8, i32, i32), (Vec3, Vec3)> = Default::default();
        let mut add = |v: Vec<Vertex>, t: Vec<u16>, near: f32, far: f32, mat: usize, square: usize, cell: Option<(u8, i32, i32)>| {
            if t.is_empty() {
                return;
            }
            let (lo, hi) = v.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |b, v| (b.0.min(v.position), b.1.max(v.position)));
            let m = Mesh { vertices: v, indices: t, texture: Some(tex_of[mat].clone()) };
            if let Some(c) = cell {
                let b = cells.entry(c).or_insert((lo, hi));
                *b = (b.0.min(lo), b.1.max(hi));
            }
            parts.push((Piece { mesh: StaticMesh::new(&m), lo, hi, near, far, mat, square, by: (lo, hi) }, cell));
        };
        // what is built and grows, by material, distance and place
        let kit = &s.kit;
        let some: Vec<usize> = (0..kit.t.len().div_ceil(40000)).collect();
        let mut order: Vec<u64> = places::spread(&some, |k| {
            (k * 40000..kit.t.len().min((k + 1) * 40000)).map(|k| {
                let t = &kit.t[k];
                let p = kit.v[t.i[0] as usize].position;
                let c = kit.reach[t.reach as usize].2;
                let at = |v: f32| ((v / c).floor() as i32 + 2048).clamp(0, 4095) as u64;
                (t.mat as u64) << 60 | (t.reach as u64) << 56 | at(p.x) << 44 | at(p.z) << 32 | k as u64
            }).collect::<Vec<u64>>()
        }).concat();
        order.sort_unstable();
        // pieces of one kind, small enough for 65536 corners
        let mut pieces: Vec<(usize, usize)> = Vec::new();
        for (k, o) in order.iter().enumerate() {
            match pieces.last_mut() {
                Some((from, to)) if k - *from < 21000 && order[*from] >> 32 == o >> 32 => *to = k + 1,
                _ => pieces.push((k, k + 1)),
            }
        }
        step(&mut show, 0.85).await;
        let made = places::spread(&pieces, |&(from, to)| {
            let mut of: std::collections::HashMap<u32, u16, Quick> = Default::default();
            let (mut v, mut t) = (Vec::new(), Vec::with_capacity((to - from) * 3));
            let plant = order[from] >> 60 == Mat::Plants as u64;
            for o in &order[from..to] {
                for i in kit.t[*o as u32 as usize].i {
                    t.push(*of.entry(i).or_insert_with(|| {
                        let mut c = kit.v[i as usize];
                        let sky = if plant { 200 } else { open.of(c.position, c.normal.truncate()) };
                        c.color[3] = (c.color[3] as u16 * sky as u16 / 255) as u8;
                        if plant {
                            c.normal.w = lit(c.position);
                        }
                        v.push(c);
                        v.len() as u16 - 1
                    }));
                }
            }
            (v, t)
        });
        for ((from, _), (v, t)) in pieces.into_iter().zip(made) {
            let o = order[from];
            let (mat, reach) = ((o >> 60) as usize, (o >> 56) as u8 & 15);
            let (x, z) = (((o >> 44) as i32 & 4095) - 2048, ((o >> 32) as i32 & 4095) - 2048);
            let r = kit.reach[reach as usize];
            add(v, t, r.0, r.1, mat, 0, match reach { 3..=5 => Some((0, x, z)), 7..=9 => Some((1, x, z)), 10..=12 => Some((3, x, z)), kit::WOOD => Some((4, x, z)), _ => None });
        }
        // trees for the woods, seen from close by
        let firs = if s.kit.woods.iter().any(|w| w.2 < 0) { FIRS } else { 0 };
        let stock = (0..TREES + BUSHES + firs).map(|i| {
            let mut k = Kit::new();
            k.sheet = s.kit.sheet;
            match kind_of(i) {
                2 => parts::fir(&mut k, Vec3::ZERO, TALL[2], -7000 - i as i32 * 13, true),
                n => parts::tree(&mut k, Vec3::ZERO, TALL[n], 7000 + i as i32 * 13, true),
            }
            [Mat::Plants, Mat::Rubber].map(|m| {
                let t: Vec<u16> = k.t.iter().filter(|t| t.reach == 3 && t.mat == m).flat_map(|t| t.i).map(|i| i as u16).collect();
                StaticMesh::new(&Mesh { vertices: k.v.clone(), indices: t, texture: Some(tex_of[m as usize].clone()) })
            })
        }).collect();
        let mut squares_of: std::collections::BTreeMap<(i32, i32), Vec<(Mat4, usize, f32)>> = Default::default();
        for (foot, h, seed) in &s.kit.woods {
            let bush = *h < 4.5;
            let r = |i: i32| parts::dice(*seed, i);
            let which = if *seed < 0 { TREES + BUSHES + (r(31) * FIRS as f32) as usize } else if bush { TREES + (r(31) * BUSHES as f32) as usize } else { (r(31) * TREES as f32) as usize };
            let size = Vec3::splat(h / TALL[kind_of(which)]) * vec3(0.9 + 0.2 * r(32), 1.0, 0.9 + 0.2 * r(33));
            let sun = (lit(*foot + Vec3::Y * (h * 0.9)) + lit(*foot + Vec3::Y * (h * 0.6))) * 0.5;
            let c = kit::REACH[kit::WOOD as usize].2;
            squares_of.entry(((foot.x / c).floor() as i32, (foot.z / c).floor() as i32)).or_default().push((Mat4::from_scale_rotation_translation(size, Quat::from_rotation_y(r(34) * 6.28), *foot), which, 0.25 + 0.75 * sun));
        }
        step(&mut show, 0.93).await;
        // the ground, block by block in three sizes
        for (square, g) in s.ground.all().into_iter().enumerate() {
            // side of a block
            let side = if g.cell < 1.0 { 32 } else { 64 };
            // (the material that covers most of a block)
            let blocks = g.n / side;
            let all: Vec<usize> = (0..blocks * blocks).collect();
            let kinds: Vec<u8> = places::spread(&all, |&b| {
                let (bi, bj) = (b % blocks, b / blocks);
                let mut share = [0u32; 4];
                for j in 0..=side {
                    for i in 0..=side {
                        let k = g.kind[(bj * side + j) * (g.n + 1) + bi * side + i];
                        share[k.0 as usize] += k.1 as u32 * if k.0 == CLIFF { 3 } else { 1 };
                    }
                }
                (0..4).max_by_key(|k| share[*k]).unwrap() as u8
            });
            // where blocks of different ones meet, both fade into the first one
            let fade = |i: usize, j: usize, most: u8| {
                let mut d = f32::MAX;
                let (bi, bj) = ((i / side) as i32, (j / side) as i32);
                for y in bj - 1..=bj + 1 {
                    for x in bi - 1..=bi + 1 {
                        if x >= 0 && y >= 0 && x < blocks as i32 && y < blocks as i32 && kinds[y as usize * blocks + x as usize] != most {
                            let far = |v: usize, b: i32| ((b * side as i32 - v as i32).max(v as i32 - (b + 1) * side as i32)).max(0) as f32;
                            d = d.min(far(i, x).hypot(far(j, y)));
                        }
                    }
                }
                // (up to 7 m, not in a straight line)
                let r = |s: f32, k: f32| places::noise2(i as f32 * g.cell / s, j as f32 * g.cell / s, k);
                (d * g.cell / (6.5 + 7.0 * r(7.0, 29.0) + 2.0 * r(2.1, 30.0)).clamp(0.6, 11.0)).min(1.0)
            };
            let made = places::spread(&all, |&b| {
                let (bi, bj) = (b % blocks, b / blocks);
                let mut out = Vec::new();
                {
                    let most = kinds[bj * blocks + bi];
                    // covered by the finer one
                    let mid = g.lo + (vec2(bi as f32, bj as f32) + 0.5) * side as f32 * g.cell;
                    if square > 0 && !std::ptr::eq(s.ground.of(mid.x, mid.y), g) {
                        return out;
                    }
                    // even ground needs no corners every metre
                    let even = square > 0 && (0..side * side).all(|k| {
                        let (i, j) = (bi * side + k % side, bj * side + k / side);
                        let h = |i: usize, j: usize| g.h[j * (g.n + 1) + i];
                        let (a, b) = (i & !1, j & !1);
                        (h(i, j) - (h(a, b) + h(a + (i & 1) * 2, b + (j & 1) * 2)) * 0.5).abs() < 0.1
                    });
                    let sizes = if square == 0 { [(0usize, 1usize, 0.0f32, 45.0f32), (1, 2, 45.0, 150.0), (2, 4, 150.0, f32::MAX)] } else if even { [(0, 1, 0.0, 0.0), (1, 2, 0.0, 200.0), (2, 4, 200.0, f32::MAX)] } else { [(0, 1, 0.0, 80.0), (1, 2, 80.0, 260.0), (2, 4, 260.0, f32::MAX)] };
                    for (l, step, near, far) in sizes {
                        if far <= near {
                            continue;
                        }
                        let m = side / step;
                        let mut v = Vec::with_capacity((m + 1) * (m + 1) + 4 * m + 4);
                        for j in 0..=m {
                            for i in 0..=m {
                                let (a, b) = (bi * side + i * step, bj * side + j * step);
                                let mut c = sky.ground(g, a, b, step, most);
                                c.color[3] = (c.color[3] as f32 * fade(a, b, most)) as u8;
                                v.push(c);
                            }
                        }
                        let mut t: Vec<u16> = Vec::new();
                        let at = |i: usize, j: usize| (j * (m + 1) + i) as u16;
                        for j in 0..m {
                            for i in 0..m {
                                t.extend([at(i, j), at(i, j + 1), at(i + 1, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1)]);
                            }
                        }
                        // a skirt over the seams
                        let rim: Vec<u16> = (0..m).map(|i| at(i, 0)).chain((0..m).map(|j| at(m, j))).chain((0..m).map(|i| at(m - i, m))).chain((0..m).map(|j| at(0, m - j))).collect();
                        for k in 0..rim.len() {
                            let (a, b) = (rim[k], rim[(k + 1) % rim.len()]);
                            let q = v.len() as u16;
                            for r in [a, b] {
                                let mut c = v[r as usize];
                                c.position.y -= (0.4 + l as f32) * (1.0 + square as f32);
                                v.push(c);
                            }
                            t.extend([a, b, q, b, q + 1, q]);
                        }
                        // what one needs to look at in this block
                        let part = |f: &dyn Fn(u8) -> bool| v.iter().all(|c| f(c.color[3]));
                        let wet = v.iter().any(|c| c.color[2] > 0);
                        let mat = match (l > 0 || low, most == CLIFF) {
                            _ if wet && l == 0 => MATS + most as usize * 4 + 3,
                            (flat, true) => MATS + 12 + 2 * flat as usize,
                            (flat, false) if part(&|a| a < 8) => MATS + 16 + flat as usize,
                            (true, _) => MATS + most as usize * 4 + 2,
                            (false, _) => MATS + most as usize * 4 + part(&|a| a > 247) as usize,
                        };
                        out.push((v, t, near, far, mat, Some((2 + square as u8 * 8, bi as i32, bj as i32))));
                    }
                }
                out
            });
            for (v, t, near, far, mat, cell) in made.into_iter().flatten() {
                add(v, t, near, far, mat, square, cell);
            }
        }
        for (square, g) in s.ground.all().into_iter().enumerate() {
            for l in &g.lids {
                let (w, d) = l.size;
                let v = (0..(w + 1) * (d + 1)).map(|k| {
                    let (i, j) = (k % (w + 1), k / (w + 1));
                    let mut v = sky.ground(g, l.from.0 + i, l.from.1 + j, 1, GRASS);
                    let q = |a: usize, b: usize| l.corner(g, a.min(w), b.min(d));
                    v.position = q(i, j);
                    v.normal = (q(i, j + 1) - q(i, j.saturating_sub(1))).cross(q(i + 1, j) - q(i.saturating_sub(1), j)).normalize().extend(1.0);
                    v
                }).collect();
                let t = (0..w * d).flat_map(|k| {
                    let (i, j) = (k % w, k / w);
                    let c = |a: usize, b: usize| ((j + b) * (w + 1) + i + a) as u16;
                    [c(0, 0), c(0, 1), c(1, 0), c(1, 0), c(0, 1), c(1, 1)]
                }).collect();
                add(v, t, 0.0, f32::MAX, MATS + GRASS as usize * 4 + 2 * low as usize, square, None);
            }
        }
        for (v, t) in &s.ground.wide {
            add(v.clone(), t.iter().flatten().map(|i| *i as u16).collect(), 0.0, f32::MAX, MATS + 18, 0, None);
        }
        let woods = squares_of.into_iter().filter_map(|((x, z), t)| cells.get(&(4, x, z)).map(|b| (b.0, b.1, t))).collect();
        let parts: Vec<Piece> = parts.into_iter().map(|(p, c)| Piece { by: c.map_or(p.by, |c| cells[&c]), ..p }).collect();
        eprintln!("look: {} parts, {:.2} s", parts.len(), t0.elapsed().as_secs_f32());
        Look { mats, parts, _keep: keep, sun, want, axes, size, squares, stock, woods, leaves: tex_of[Mat::Plants as usize].clone(), stones: tex_of[Mat::Rock as usize].clone(), shade: SunAt { z: if s.grass.is_some() { shade_at.z } else { Vec::new() }, ..shade_at }, turf: Default::default() }
    }
}

/// Draw the map; false if there is none.
pub fn draw(cam: Vec3, reach: f32, l: &places::Light, sees: impl Fn(Vec3, Vec3) -> bool) -> bool {
    let want = wanted();
    let low = want == Quality::Low;
    SCENE.with(|s| {
        let mut s = s.borrow_mut();
        let Some((scene, look)) = s.as_mut() else { return false };
        if look.as_ref().is_none_or(|k| k.sun != l.sun || k.want != want) {
            *look = None;
            // (without a bar it never waits)
            let made = ::core::pin::pin!(Look::new(scene, l.sun, want, None)).poll(&mut ::core::task::Context::from_waker(::core::task::Waker::noop()));
            let ::core::task::Poll::Ready(made) = made else { return false };
            *look = Some(made);
        }
        let look = look.as_mut().unwrap();
        for m in look.mats.iter().flatten() {
            m.set_uniform("CamPos", cam);
            m.set_uniform("SunDir", l.sun.normalize());
            m.set_uniform("SunColor", l.sun_col);
            m.set_uniform("FogColor", l.haze);
            m.set_uniform("FogRange", l.fog);
            m.set_uniform("SunS", look.axes[0]);
            m.set_uniform("SunT", look.axes[1]);
            m.set_uniform("SunD", look.axes[2]);
            m.set_uniform("SunF", look.axes[3]);
            m.set_uniform("Cfg", Vec4::new(l.night as u8 as f32, l.time % 1000.0, look.size, 0.0));
        }
        let mut seen: Vec<(bool, f32, &Piece)> = look
            .parts
            .iter()
            .map(|p| (p.mat == Mat::Plants as usize, cam.distance(cam.clamp(p.by.0, p.by.1)) / if low { reach.min(1.0) * if p.mat == Mat::Plants as usize { 0.4 } else { 0.6 } } else { reach.min(1.35) }, p))
            .filter(|(_, d, p)| *d >= p.near && *d < p.far && sees(p.lo, p.hi))
            .collect();
        // near ones first, they hide the rest; what has holes last
        seen.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let mut on = (usize::MAX, 0);
        for (_, _, p) in seen {
            let Some(m) = &look.mats[p.mat] else { continue };
            if on != (p.mat, p.square) {
                on = (p.mat, p.square);
                if (MATS..MATS + 18).contains(&p.mat) {
                    m.set_uniform("Area", look.squares[p.square]);
                }
                gl_use_material(m);
            }
            p.mesh.draw_near_first(cam, &sees);
        }
        // grass around the camera, one new square in a frame
        if let Some(grow) = &scene.grass {
            const S: f32 = 20.0;
            let far = if low { 26.0 * reach.min(1.0) } else { 52.0 * reach.min(1.35) };
            let c = |v: f32| (v / S).floor() as i32;
            let mut near: Vec<(f32, (i32, i32))> = (c(cam.x - far)..=c(cam.x + far)).flat_map(|x| (c(cam.z - far)..=c(cam.z + far)).map(move |z| (x, z))).filter_map(|(x, z)| {
                let lo = vec2(x as f32, z as f32) * S;
                let q = vec2(cam.x, cam.z);
                let d = q.distance(q.clamp(lo, lo + S));
                (d < far && cam.y - scene.ground.at(cam.x, cam.z) < far * 1.5).then_some((d, (x, z)))
            }).collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut new = if look.turf.is_empty() { 12 } else { 1 };
            for (_, q) in &near {
                if new > 0 && !look.turf.contains_key(q) {
                    new -= 1;
                    let mut k = Kit::new();
                    k.sheet = scene.kit.sheet;
                    grow(&mut k, &scene.ground, vec2(q.0 as f32, q.1 as f32) * S, S);
                    let made = (!k.t.is_empty() && k.v.len() < 65_536).then(|| {
                        let (lo, hi) = k.v.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |b, v| (b.0.min(v.position), b.1.max(v.position)));
                        let mut v = k.v;
                        for c in &mut v {
                            if c.normal.w == 0.0 {
                                c.normal.w = look.shade.at(c.position);
                            }
                        }
                        // half of it is only drawn close by
                        // (the last one: stones)
                        ([0, 1, 2].map(|r| StaticMesh::new(&Mesh { vertices: v.clone(), indices: k.t.iter().filter(|t| r == if t.mat != Mat::Plants { 2 } else { (t.reach != 2) as usize }).flat_map(|t| t.i).map(|i| i as u16).collect(), texture: Some(if r == 2 { look.stones.clone() } else { look.leaves.clone() }) })), lo, hi)
                    });
                    look.turf.insert(*q, made);
                }
            }
            if look.turf.len() > 220 {
                look.turf.retain(|q, _| near.iter().any(|n| n.1 == *q));
            }
            if let Some(m) = look.mats[Mat::Rock as usize].as_ref() {
                gl_use_material(m);
                for (_, q) in near.iter().filter(|n| n.0 < far * 0.6) {
                    if let Some(Some((mesh, lo, hi))) = look.turf.get(q).filter(|t| t.as_ref().is_some_and(|t| sees(t.1, t.2))) {
                        let _ = (lo, hi);
                        mesh[2].draw();
                    }
                }
            }
            if let Some(m) = look.mats[Mat::Plants as usize].as_ref() {
                gl_use_material(m);
                for (d, q) in &near {
                    let Some(Some((mesh, lo, hi))) = look.turf.get(q) else { continue };
                    if sees(*lo, *hi) {
                        mesh[0].draw();
                        if *d < far * 0.45 {
                            mesh[1].draw();
                        }
                    }
                }
            }
        }
        // trees close by
        let k = if low { reach.min(1.0) * 0.4 } else { reach.min(1.35) };
        let near: Vec<&(Mat4, usize, f32)> = look.woods.iter().filter(|w| cam.distance(cam.clamp(w.0, w.1)) < kit::WOOD_NEAR * k && sees(w.0, w.1)).flat_map(|w| &w.2).filter(|t| {
            let (p, h) = (t.0.w_axis.truncate(), t.0.y_axis.y * TALL[kind_of(t.1)]);
            sees(p - vec3(h, 0.5, h) * 0.45, p + vec3(h * 0.45, h * 1.1, h * 0.45))
        }).collect();
        for (part, mat) in [(1, Mat::Rubber), (0, Mat::Plants)] {
            let Some(m) = look.mats[mat as usize].as_ref().filter(|_| !near.is_empty()) else { continue };
            for (at, which, sun) in &near {
                if part == 0 {
                    m.set_uniform("Wood", Vec4::new(*sun, 1.0, 0.0, 0.0));
                }
                gl_use_material(m);
                unsafe { get_internal_gl() }.quad_gl.push_model_matrix(*at);
                look.stock[*which][part].draw();
                unsafe { get_internal_gl() }.quad_gl.pop_model_matrix();
            }
            if part == 0 {
                m.set_uniform("Wood", Vec4::ZERO);
            }
        }
        gl_use_default_material();
        true
    })
}
