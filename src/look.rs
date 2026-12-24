//! The modern look: scanned materials with normals and roughness, a picture
//! of the sun's shadows, the open sky worked out for every corner, plants cut
//! out of scans. Shared by all maps that are made this way; the materials are
//! in assets/look/ (sources: docs/LOOK.md).
use super::*;
#[cfg(target_arch = "wasm32")]
use crate::platform::std;

#[cfg(test)]
pub mod check;
pub mod kit;
pub mod parts;
mod shade;

use kit::{Kit, Mat, MATS};
use shade::Sky;

/// `TRYP_LOOK=1`: the look test takes the place of the quarry.
pub fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("TRYP_LOOK").is_some())
}

/// What a map hands over to be drawn.
pub struct Scene {
    pub kit: Kit,
    pub ground: Ground,
    /// where shadows of the sun are sharp: low and high corner
    pub sharp: (Vec3, Vec3),
}

/// Ground every half metre in the middle, coarser around it.
pub struct Ground {
    /// low corner and cells of the fine square
    pub lo: Vec2,
    pub n: usize,
    pub h: Vec<f32>,
    /// for every corner of it: the second material (see `PAIRS`) and its share, and how wet it is
    pub kind: Vec<(u8, u8, u8)>,
    /// picture of the colours, 4 dots to the metre
    pub air: Vec<u8>,
    /// around it
    pub wide: Vec<(Vec<Vertex>, Vec<[u32; 3]>)>,
    pub wide_air: (usize, Vec<u8>),
}

/// The second materials over dirt.
pub const GRASS: u8 = 0;
pub const GRAVEL: u8 = 1;
pub const ASPHALT: u8 = 2;
pub const CLIFF: u8 = 3;
/// name of the picture, how many times a metre it repeats, mean brightness
const PAIRS: [(&str, f32, f32); 4] = [("grass", 0.45, 0.193), ("gravel", 0.62, 0.0584), ("asphalt", 0.40, 0.0869), ("rock", 0.0, 0.150)];
const DIRT: (f32, f32) = (0.40, 0.0853);
/// side of the blocks of ground
const BLOCK: usize = 32;

impl Ground {
    pub fn at(&self, x: f32, z: f32) -> f32 {
        let (u, w) = (((x - self.lo.x) * 2.0).clamp(0.0, self.n as f32 - 0.001), ((z - self.lo.y) * 2.0).clamp(0.0, self.n as f32 - 0.001));
        let (i, j) = (u as usize, w as usize);
        let (u, w) = (u - i as f32, w - j as f32);
        let q = |i: usize, j: usize| self.h[j * (self.n + 1) + i];
        if u + w <= 1.0 { q(i, j) + (q(i + 1, j) - q(i, j)) * u + (q(i, j + 1) - q(i, j)) * w } else { q(i + 1, j + 1) + (q(i, j + 1) - q(i + 1, j + 1)) * (1.0 - u) + (q(i + 1, j) - q(i + 1, j + 1)) * (1.0 - w) }
    }

    pub fn slope(&self, x: f32, z: f32) -> Vec3 {
        self.normal(((x - self.lo.x).max(0.0) * 2.0) as usize, ((z - self.lo.y).max(0.0) * 2.0) as usize, 1)
    }

    fn corner(&self, i: usize, j: usize) -> Vec3 {
        Vec3::new(self.lo.x + i as f32 * 0.5, self.h[j * (self.n + 1) + i], self.lo.y + j as f32 * 0.5)
    }

    fn normal(&self, i: usize, j: usize, e: usize) -> Vec3 {
        let g = |a: usize, b: usize| self.h[b.min(self.n) * (self.n + 1) + a.min(self.n)];
        let (a, b) = ((i.saturating_sub(e), (i + e).min(self.n)), (j.saturating_sub(e), (j + e).min(self.n)));
        Vec3::new((g(a.0, j) - g(a.1, j)) / ((a.1 - a.0) as f32 * 0.5), 1.0, (g(i, b.0) - g(i, b.1)) / ((b.1 - b.0) as f32 * 0.5)).normalize()
    }
}

struct Piece {
    mesh: StaticMesh,
    lo: Vec3,
    hi: Vec3,
    near: f32,
    far: f32,
    /// which of `Look::mats`
    mat: usize,
    /// the box `near` and `far` go by
    by: (Vec3, Vec3),
}

struct Look {
    mats: Vec<Option<Material>>,
    parts: Vec<Piece>,
    /// the pictures; the materials don't keep them alive
    _keep: Vec<Texture2D>,
    sun: Vec3,
    low: bool,
    axes: [Vec4; 3],
    size: f32,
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
    static WANT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The graphics preset LOW: small pictures, plain shadows, shorter reach.
pub fn set_low(low: bool) {
    WANT.with(|w| w.set(low));
}

/// What a browser has to fetch before `enter`.
#[cfg(target_arch = "wasm32")]
pub fn files() -> Vec<String> {
    let dir = if WANT.with(|w| w.get()) { "assets/look/low" } else { "assets/look" };
    let mut names: Vec<&str> = DRAWN.iter().flat_map(|d| [d.1, d.2]).filter(|n| !n.is_empty() && *n != "plants").collect();
    names.extend(["plants_c", "plants_a", "grass_c", "grass_n", "asphalt_c", "asphalt_n"]);
    names.sort_unstable();
    names.dedup();
    let mut f: Vec<String> = names.iter().map(|n| format!("{dir}/{n}.jpg")).collect();
    f.push("assets/look/props.bin".into());
    f.extend([".hgt", "_wide.hgt", "_far.hgt", ".json", ".jpg", "_wide.jpg"].map(|e| format!("data/places/Quarry_look{e}")));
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

/// How each material is drawn: switches of the shader, colour, normals.
const DRAWN: [(&str, &str, &str); MATS] = [
    ("SOLID;SCALE 0.33;MEAN 0.60;STREAK 0.8;RUN 0.86;DUST 1.0;BUMP 0.9;REFL 0.6", "concrete_c", "concrete_n"),
    ("SOLID;SCALE 0.42;MEAN 0.667;STREAK 0.7;RUN 0.355;DUST 0.8;BUMP 1.0;REFL 1.2", "sheet_c", "sheet_n"),
    ("SOLID;METAL;SCALE 0.7;BUMP 0.8;REFL 1.2", "metal_c", "metal_n"),
    ("SOLID;SCALE 0.9;MEAN 0.28;STREAK 0.0;RUN 1.0;DUST 0.7;BUMP 0.5;REFL 0.7", "dirt_c", "dirt_n"),
    ("GLASS;BUMP 0.0;REFL 9.0", "metal_c", "metal_n"),
    ("SOLID;SCALE 0.62;MEAN 0.237;STREAK 0.0;RUN 1.0;DUST 0.0;BUMP 1.3;REFL 0.6", "gravel_c", "gravel_n"),
    ("SOLID;SCALE 0.55;MEAN 0.384;STREAK 0.0;RUN 1.0;DUST 0.5;BUMP 1.2;REFL 0.5", "rock_c", "rock_n"),
    ("PROPS;BUMP 0.0;REFL 1.0", "props_c", "props_n"),
    ("PLANTS", "plants", ""),
];

/// Take in what a map made.
pub fn enter(scene: Scene) {
    for (i, r) in scene.kit.reach.iter().enumerate() {
        let n = |m: bool| scene.kit.t.iter().filter(|t| t.reach as usize == i && (t.mat == Mat::Plants) == m).count();
        eprintln!("look: {:?} m: {} built, {} plants", (r.0, r.1), n(false), n(true));
    }
    eprintln!("look: {} corners, {} triangles, {} things", scene.kit.v.len(), scene.kit.t.len(), scene.kit.things.len());
    SCENE.with(|s| *s.borrow_mut() = Some((scene, None)));
}

impl Look {
    fn new(s: &mut Scene, sun: Vec3, low: bool) -> Look {
        use macroquad::miniquad::{Comparison, CullFace, PipelineParams, UniformType};
        LOW.with(|l| l.set(low));
        let t0 = std::time::Instant::now();
        let mut sky = Sky::new(s);
        let (img, axes) = sky.sun(sun, s.sharp, if low { 1024 } else { 2048 });
        sky.open(if cfg!(target_arch = "wasm32") || low { 14 } else { 40 }, s.sharp);
        eprintln!("look: light {:.2} s", t0.elapsed().as_secs_f32());
        let size = img.width as f32;
        let mut keep: Vec<Texture2D> = Vec::new();
        // unpacking them takes longest, so all cores do it
        let names: Vec<&str> = DRAWN.iter().flat_map(|d| [d.1, d.2]).filter(|n| !n.is_empty() && *n != "plants").chain(["plants_c", "plants_a", "grass_c", "grass_n", "asphalt_c", "asphalt_n"]).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        let dir = dir();
        let read = places::spread(&names, |n| picture(dir, n));
        let pictures: std::collections::HashMap<&str, Image> = names.into_iter().zip(read).collect();
        let picture = |n: &str| pictures.get(n).cloned().unwrap_or_else(|| picture(dir, n));
        let mut named: std::collections::HashMap<String, Texture2D> = Default::default();
        let mut get = |n: &str, keep: &mut Vec<Texture2D>| {
            named
                .entry(n.to_string())
                .or_insert_with(|| {
                    let img = if n == "plants" {
                        let (mut c, a) = (picture("plants_c"), picture("plants_a"));
                        c.bytes.chunks_exact_mut(4).zip(a.bytes.chunks_exact(4)).for_each(|(c, a)| c[3] = a[0]);
                        c
                    } else if let Some(n) = n.strip_suffix("_all") {
                        // brightness, normal and roughness in one: a look at each dot instead of two
                        let (mut c, m) = (picture(&format!("{n}_c")), picture(&format!("{n}_n")));
                        for (c, m) in c.bytes.chunks_exact_mut(4).zip(m.bytes.chunks_exact(4)) {
                            let l = [0, 1, 2].map(|k| c[k] as f32).iter().zip([0.30, 0.55, 0.15]).map(|(c, w)| c * c * w).sum::<f32>().sqrt();
                            c.copy_from_slice(&[l as u8, m[0], m[1], m[2]]);
                        }
                        c
                    } else {
                        picture(n)
                    };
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
        let shade = Texture2D::from_image(&img);
        shade.set_filter(FilterMode::Nearest);
        keep.push(shade.clone());
        let vs = FOG_VS.replace("varying lowp", "varying highp");
        // the sun at a point, for what is lit corner by corner
        let lit = |p: Vec3| {
            let q = p.extend(1.0);
            let (x, y, z) = (q.dot(axes[0]), q.dot(axes[1]), q.dot(axes[2]) + 0.35);
            if x < 2.0 || y < 2.0 || x > size - 3.0 || y > size - 3.0 {
                return 1.0;
            }
            [(0, 0), (1, 0), (0, 1), (1, 1)].iter().filter(|o| {
                let k = ((y as usize + o.1) * img.width as usize + x as usize + o.0) * 4;
                z >= img.bytes[k] as f32 + img.bytes[k + 1] as f32 / 255.0
            }).count() as f32 * 0.25
        };
        let make = |set: &str, tex: &[(&str, Texture2D)], extra: &[(&str, Vec4)]| {
            let names = ["CamPos", "SunDir", "SunColor", "FogColor"];
            let mut uniforms: Vec<UniformDesc> = names.iter().map(|n| UniformDesc::new(n, UniformType::Float3)).collect();
            uniforms.push(UniformDesc::new("FogRange", UniformType::Float2));
            uniforms.extend(["SunS", "SunT", "SunD", "Cfg"].iter().map(|n| UniformDesc::new(n, UniformType::Float4)));
            uniforms.extend(extra.iter().map(|e| UniformDesc::new(e.0, UniformType::Float4)));
            let params = MaterialParams {
                pipeline_params: PipelineParams { depth_write: true, depth_test: Comparison::LessOrEqual, cull_face: if set.starts_with("PLANTS") { CullFace::Nothing } else { CullFace::Back }, ..Default::default() },
                uniforms,
                textures: tex.iter().map(|t| t.0.to_string()).collect(),
                ..Default::default()
            };
            let set = shader(&if low { format!("LOW;{set}") } else { set.to_string() });
            let source = if set.contains("PLANTS") { ShaderSource::Glsl { vertex: include_str!("look/plants_vs.glsl"), fragment: include_str!("look/plants_fs.glsl") } } else { ShaderSource::Glsl { vertex: &vs, fragment: &set } };
            let m = load_material(source, params).map_err(|e| eprintln!("look: material failed ({e:?})")).ok()?;
            for (n, t) in tex {
                m.set_texture(n, t.clone());
            }
            for (n, v) in extra {
                m.set_uniform(n, *v);
            }
            Some(m)
        };
        let mut mats = Vec::new();
        let mut tex_of = Vec::new();
        for (set, c, n) in DRAWN {
            let tex = if n.is_empty() { Vec::new() } else { vec![("Shade", shade.clone()), ("Nrm", get(n, &mut keep))] };
            mats.push(make(set, &tex, &[]));
            tex_of.push(get(c, &mut keep));
        }
        let air = upload(&Image { bytes: std::mem::take(&mut sky.air), width: (s.ground.n * 2) as u16, height: (s.ground.n * 2) as u16 }, false);
        keep.push(air.clone());
        let area = Vec4::new(s.ground.lo.x, s.ground.lo.y, s.ground.n as f32 * 0.5, 0.0);
        for (k, (b, scale, mean)) in PAIRS.iter().enumerate() {
            let tex = [("Shade", shade.clone()), ("Map", air.clone()), ("TexB", get(&format!("{b}_all"), &mut keep))];
            let mean = [("Area", area), ("Mean", Vec4::new(DIRT.1, *mean, DIRT.0, *scale))];
            let set = if k == CLIFF as usize { "GROUND;CLIFF;BUMP 1.1;REFL 0.5;HUE vec3(1.144, 0.967, 0.835)" } else if k == GRASS as usize { "GROUND;TURF;BUMP 1.0;REFL 0.3;HUE vec3(1.106, 0.994, 0.809)" } else { "GROUND;BUMP 1.0;REFL 0.6;HUE vec3(1.010, 1.002, 0.971)" };
            // both materials; only the second; far off; with puddles
            for more in ["DRY;", "DRY;ONE;", "FLAT;", ""] {
                mats.push(make(&format!("{more}{set}"), &tex, &mean));
                tex_of.push(get("dirt_all", &mut keep));
            }
        }
        // the first one alone
        let tex = [("Shade", shade.clone()), ("Map", air.clone()), ("TexB", get("dirt_all", &mut keep))];
        for more in ["DRY;ONE;ONLYDIRT;", "FLAT;ONLYDIRT;"] {
            mats.push(make(&format!("{more}GROUND;BUMP 1.0;REFL 0.6"), &tex, &[("Area", area), ("Mean", Vec4::new(DIRT.1, DIRT.1, DIRT.0, DIRT.0))]));
            tex_of.push(get("dirt_all", &mut keep));
        }
        let (n, bytes) = &s.ground.wide_air;
        let wide = upload(&Image { bytes: bytes.clone(), width: *n as u16, height: *n as u16 }, false);
        keep.push(wide.clone());
        let tex = [("Shade", shade.clone()), ("TexB", get("rock_all", &mut keep))];
        mats.push(make("FLAT;FARGROUND;BUMP 1.0;REFL 0.0", &tex, &[]));
        tex_of.push(wide);
        let mut parts = Vec::new();
        // what stands in for each other goes by the same box: kind, x, z
        let mut cells: std::collections::HashMap<(u8, i32, i32), (Vec3, Vec3)> = Default::default();
        let mut add = |v: Vec<Vertex>, t: Vec<u16>, near: f32, far: f32, mat: usize, cell: Option<(u8, i32, i32)>| {
            if t.is_empty() {
                return;
            }
            let (lo, hi) = v.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |b, v| (b.0.min(v.position), b.1.max(v.position)));
            let m = Mesh { vertices: v, indices: t, texture: Some(tex_of[mat].clone()) };
            if let Some(c) = cell {
                let b = cells.entry(c).or_insert((lo, hi));
                *b = (b.0.min(lo), b.1.max(hi));
            }
            parts.push((Piece { mesh: StaticMesh::new(&m), lo, hi, near, far, mat, by: (lo, hi) }, cell));
        };
        // what is built and grows, by material, distance and place
        let mut order: Vec<(usize, u8, i32, i32, usize)> = s.kit.t.iter().enumerate().map(|(k, t)| {
            let p = s.kit.v[t.i[0] as usize].position;
            let c = s.kit.reach[t.reach as usize].2;
            (t.mat as usize, t.reach, (p.x / c).floor() as i32, (p.z / c).floor() as i32, k)
        }).collect();
        order.sort_unstable();
        let mut k = 0;
        while k < order.len() {
            let key = |o: &(usize, u8, i32, i32, usize)| (o.0, o.1, o.2, o.3);
            let mut of = std::collections::HashMap::new();
            let (mut v, mut t) = (Vec::new(), Vec::new());
            let from = k;
            while k < order.len() && key(&order[k]) == key(&order[from]) && v.len() < 65000 && t.len() < 190000 {
                for i in s.kit.t[order[k].4].i {
                    t.push(*of.entry(i).or_insert_with(|| {
                        let mut c = s.kit.v[i as usize];
                        c.color[3] = (c.color[3] as u16 * sky.of[i as usize] as u16 / 255) as u8;
                        if s.kit.t[order[from].4].mat == Mat::Plants {
                            c.normal.w = lit(c.position);
                        }
                        v.push(c);
                        v.len() as u16 - 1
                    }));
                }
                k += 1;
            }
            let r = s.kit.reach[order[from].1 as usize];
            let (_, reach, x, z, _) = order[from];
            add(v, t, r.0, r.1, order[from].0, match reach { 3..=5 => Some((0, x, z)), 7..=9 => Some((1, x, z)), 10..=12 => Some((3, x, z)), _ => None });
        }
        // the ground, block by block in three sizes
        let g = &s.ground;
        // (the material that covers most of a block)
        let blocks = g.n / BLOCK;
        let kinds: Vec<u8> = (0..blocks * blocks).map(|b| {
            let (bi, bj) = (b % blocks, b / blocks);
            let mut share = [0u32; 4];
            for j in 0..=BLOCK {
                for i in 0..=BLOCK {
                    let k = g.kind[(bj * BLOCK + j) * (g.n + 1) + bi * BLOCK + i];
                    share[k.0 as usize] += k.1 as u32 * if k.0 == CLIFF { 3 } else { 1 };
                }
            }
            (0..4).max_by_key(|k| share[*k]).unwrap() as u8
        }).collect();
        // where blocks of different ones meet, both fade into the first one
        let fade = |i: usize, j: usize, most: u8| {
            let mut d = f32::MAX;
            let (bi, bj) = ((i / BLOCK) as i32, (j / BLOCK) as i32);
            for y in bj - 1..=bj + 1 {
                for x in bi - 1..=bi + 1 {
                    if x >= 0 && y >= 0 && x < blocks as i32 && y < blocks as i32 && kinds[y as usize * blocks + x as usize] != most {
                        let far = |v: usize, b: i32| ((b * BLOCK as i32 - v as i32).max(v as i32 - (b + 1) * BLOCK as i32)).max(0) as f32;
                        d = d.min(far(i, x).hypot(far(j, y)));
                    }
                }
            }
            (d / 7.0).min(1.0)
        };
        for bj in 0..blocks {
            for bi in 0..blocks {
                let most = kinds[bj * blocks + bi];
                for (l, step, near, far) in [(0usize, 1usize, 0.0f32, 45.0f32), (1, 2, 45.0, 150.0), (2, 4, 150.0, f32::MAX)] {
                    let m = BLOCK / step;
                    let mut v = Vec::with_capacity((m + 1) * (m + 1) + 4 * m + 4);
                    for j in 0..=m {
                        for i in 0..=m {
                            let (a, b) = (bi * BLOCK + i * step, bj * BLOCK + j * step);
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
                            c.position.y -= 0.4 + l as f32;
                            v.push(c);
                        }
                        t.extend([a, b, q, b, q + 1, q]);
                    }
                    // what one needs to look at in this block
                    let part = |f: &dyn Fn(u8) -> bool| v.iter().all(|c| f(c.color[3]));
                    let low = LOW.with(|l| l.get());
                    let wet = v.iter().any(|c| c.color[2] > 0);
                    let mat = match (l > 0 || low, most == CLIFF) {
                        _ if wet && l == 0 => MATS + most as usize * 4 + 3,
                        (flat, true) => MATS + 12 + 2 * flat as usize,
                        (flat, false) if part(&|a| a < 8) => MATS + 16 + flat as usize,
                        (true, _) => MATS + most as usize * 4 + 2,
                        (false, _) => MATS + most as usize * 4 + part(&|a| a > 247) as usize,
                    };
                    add(v, t, near, far, mat, Some((2, bi as i32, bj as i32)));
                }
            }
        }
        for (v, t) in &s.ground.wide {
            add(v.clone(), t.iter().flatten().map(|i| *i as u16).collect(), 0.0, f32::MAX, MATS + 18, None);
        }
        let parts: Vec<Piece> = parts.into_iter().map(|(p, c)| Piece { by: c.map_or(p.by, |c| cells[&c]), ..p }).collect();
        eprintln!("look: {} parts, {:.2} s", parts.len(), t0.elapsed().as_secs_f32());
        Look { mats, parts, _keep: keep, sun, low, axes, size }
    }
}

/// Draw the map; false if there is none.
pub fn draw(cam: Vec3, reach: f32, l: &places::Light, sees: impl Fn(Vec3, Vec3) -> bool) -> bool {
    let low = WANT.with(|w| w.get());
    SCENE.with(|s| {
        let mut s = s.borrow_mut();
        let Some((scene, look)) = s.as_mut() else { return false };
        if look.as_ref().is_none_or(|k| k.sun != l.sun || k.low != low) {
            *look = None;
            *look = Some(Look::new(scene, l.sun, low));
        }
        let look = look.as_ref().unwrap();
        for m in look.mats.iter().flatten() {
            m.set_uniform("CamPos", cam);
            m.set_uniform("SunDir", l.sun.normalize());
            m.set_uniform("SunColor", l.sun_col);
            m.set_uniform("FogColor", l.haze);
            m.set_uniform("FogRange", l.fog);
            m.set_uniform("SunS", look.axes[0]);
            m.set_uniform("SunT", look.axes[1]);
            m.set_uniform("SunD", look.axes[2]);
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
        let mut on = usize::MAX;
        for (_, _, p) in seen {
            let Some(m) = &look.mats[p.mat] else { continue };
            if on != p.mat {
                on = p.mat;
                gl_use_material(m);
            }
            p.mesh.draw_near_first(cam, &sees);
        }
        gl_use_default_material();
        true
    })
}
