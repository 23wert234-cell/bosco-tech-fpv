//! How gates look: the start arch and the gates of the course, built once as
//! meshes of tubes, pads, printed cloth, feet and bags. All of it takes its
//! colours from one picture, `assets/gates.jpg` (tools/gate_art.py), so a gate
//! is one draw call. Nothing of it is solid.
use super::*;
use macroquad::models::{Mesh, StaticMesh};

const PICTURE: &str = "assets/gates.jpg";
/// Read and unpacked on another thread (`later`).
pub fn picture() -> Image {
    let p = std::fs::read(PICTURE).ok().and_then(|b| jpeg::decode(&b));
    p.map_or_else(|| Image::gen_image_color(1, 1, GRAY), |(w, h, bytes)| Image { width: w as u16, height: h as u16, bytes })
}

/// Size of the picture, and where its parts are: x, y, width, height.
const SIZE: (f32, f32) = (2048.0, 1024.0);
type Part = [f32; 4];
const START: Part = [0.0, 0.0, 2048.0, 320.0];
const FINISH: Part = [0.0, 328.0, 1344.0, 420.0];
const GATE: Part = [1352.0, 328.0, 696.0, 316.0];
const SLEEVE: Part = [0.0, 756.0, 1344.0, 190.0];
const PAD: Part = [1352.0, 652.0, 696.0, 72.0];
const METAL: Part = [1352.0, 732.0, 340.0, 140.0];
const BAG: Part = [1700.0, 732.0, 348.0, 140.0];
const DARK: Part = [1352.0, 880.0, 160.0, 66.0];
const PLAIN: Part = [1520.0, 880.0, 160.0, 66.0];

/// A pad is this long, m.
const PAD_LEN: f32 = 1.4;
/// Roughness of cloth and pads, and of the boxes at the corners: what is above 1
/// is how bright they stay at night (FOG_FS).
const CLOTH: f32 = 1.72;
const MARK: f32 = 1.95;
const ALU: [f32; 3] = [0.80, 0.82, 0.85];
const ORANGE: [f32; 3] = [1.0, 0.55, 0.0];
const BLUE: [f32; 3] = [0.10, 0.50, 1.0];

/// Half the way between the posts of the start arch, and how high they are.
pub const ARCH: (f32, f32) = (4.0, 4.4);
/// The lamps of the arch: how many, their distance, radius, height.
const LAMPS: (usize, f32, f32, f32) = (5, 0.52, 0.17, 3.42);

fn uv(p: Part, u: f32, v: f32) -> Vec2 {
    // half a dot inside, or the next part shines through
    let at = |o: f32, l: f32, t: f32| o + 0.5 + (l - 1.0) * t.clamp(0.0, 1.0);
    vec2(at(p[0], p[2], u) / SIZE.0, at(p[1], p[3], v) / SIZE.1)
}

/// Where something stands: x across, y up, z the way one flies.
struct Build {
    o: Vec3,
    x: Vec3,
    z: Vec3,
    v: Vec<Vertex>,
    i: Vec<u16>,
}

impl Build {
    fn new(o: Vec3, x: Vec3, z: Vec3) -> Build {
        Build { o, x, z, v: Vec::new(), i: Vec::new() }
    }

    fn dir(&self, d: Vec3) -> Vec3 {
        self.x * d.x + Vec3::Y * d.y + self.z * d.z
    }

    fn vert(&mut self, p: Vec3, n: Vec3, t: Vec2, c: [f32; 3], rough: f32) -> u16 {
        let n = self.dir(n).normalize_or(Vec3::Y);
        let mut v = Vertex::new2(self.o + self.dir(p), t, Color::new(c[0], c[1], c[2], 1.0));
        v.normal = n.extend(rough);
        self.v.push(v);
        (self.v.len() - 1) as u16
    }

    fn quad(&mut self, a: u16, b: u16, c: u16, d: u16) {
        self.i.extend([a, b, c, a, c, d]);
    }

    /// A round bar with `n` sides; `wide` of the part goes round it.
    fn tube(&mut self, a: Vec3, b: Vec3, r: f32, n: usize, part: Part, u: (f32, f32), c: [f32; 3], rough: f32) {
        let d = (b - a).normalize_or(Vec3::Y);
        let s = d.cross(if d.y.abs() > 0.9 { Vec3::X } else { Vec3::Y }).normalize_or(Vec3::X);
        let t = d.cross(s);
        let first = self.v.len() as u16;
        for k in 0..=n {
            let (sn, cs) = (k as f32 / n as f32 * std::f32::consts::TAU).sin_cos();
            let m = s * cs + t * sn;
            for (p, u) in [(a, u.0), (b, u.1)] {
                self.vert(p + m * r, m, uv(part, u, k as f32 / n as f32), c, rough);
            }
        }
        for k in 0..n as u16 {
            let i = first + 2 * k;
            self.quad(i, i + 1, i + 3, i + 2);
        }
    }

    fn alu(&mut self, a: Vec3, b: Vec3, r: f32, n: usize) {
        self.tube(a, b, r, n, METAL, (0.0, (a.distance(b) / 2.0).min(1.0)), ALU, 0.34);
    }

    /// A bar in its pads, one after the other, with a strap where two meet.
    fn padded(&mut self, a: Vec3, b: Vec3, r: f32, c: [f32; 3]) {
        let len = a.distance(b);
        let n = (len / PAD_LEN).ceil().max(1.0);
        for k in 0..n as usize {
            let at = |t: f32| a.lerp(b, (t * PAD_LEN / len).min(1.0));
            let end = ((len / PAD_LEN) - k as f32).min(1.0);
            self.tube(at(k as f32), at(k as f32 + end), r, 10, PAD, (0.0, end), c, CLOTH);
            if k > 0 {
                let d = (b - a) / len * 0.025;
                self.tube(at(k as f32) - d, at(k as f32) + d, r + 0.006, 10, DARK, (0.0, 1.0), [1.0; 3], 0.6);
            }
        }
    }

    fn block(&mut self, lo: Vec3, hi: Vec3, part: Part, c: [f32; 3], rough: f32) {
        for axis in 0..3 {
            for s in [-1.0f32, 1.0] {
                let mut n = Vec3::ZERO;
                n[axis] = s;
                let (j, k) = ((axis + 1) % 3, (axis + 2) % 3);
                let q = [(0.0f32, 0.0f32), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|(a, b)| {
                    let mut p = if s > 0.0 { hi } else { lo };
                    p[j] = lo[j] + (hi[j] - lo[j]) * a;
                    p[k] = lo[k] + (hi[k] - lo[k]) * b;
                    self.vert(p, n, uv(part, a, b), c, rough)
                });
                self.quad(q[0], q[1], q[2], q[3]);
            }
        }
    }

    /// Cloth between four corners (foot left, foot right, top right, top left
    /// as one sees them flying), pulled in between where it is held. One reads
    /// it from both sides. `up`: the print runs upwards.
    fn cloth(&mut self, q: [Vec3; 4], n: (usize, usize), deep: f32, part: Part, c: [f32; 3], up: bool) {
        let out = (q[1] - q[0]).cross(q[3] - q[0]).normalize_or(Vec3::NEG_Z);
        let at = |s: f32, t: f32| {
            let p = q[0].lerp(q[1], s).lerp(q[3].lerp(q[2], s), t);
            // full in the middle, with soft waves from side to side
            let w = 16.0 * s * (1.0 - s) * t * (1.0 - t);
            p + out * deep * (w * (0.6 + 0.4 * (s * 23.0 + t * 3.0).sin()) + 0.25 * (s * 9.0).sin() * (1.0 - t))
        };
        for back in [false, true] {
            let first = self.v.len() as u16;
            for j in 0..=n.1 {
                for i in 0..=n.0 {
                    let (s, t) = (i as f32 / n.0 as f32, j as f32 / n.1 as f32);
                    let e = 0.01;
                    let m = (at(s + e, t) - at(s - e, t)).cross(at(s, t + e) - at(s, t - e)).normalize_or(out);
                    let (m, s0) = if back { (-m, 1.0 - s) } else { (m, s) };
                    let t0 = if up { uv(part, t, s0) } else { uv(part, s0, 1.0 - t) };
                    self.vert(at(s, t) + m * 0.006, m, t0, c, CLOTH);
                }
            }
            let w = n.0 as u16 + 1;
            for j in 0..n.1 as u16 {
                for i in 0..n.0 as u16 {
                    let a = first + j * w + i;
                    self.quad(a, a + 1, a + w + 1, a + w);
                }
            }
        }
    }

    /// A lattice of four tubes with struts, `w` wide, as stages are made of.
    fn truss(&mut self, a: Vec3, b: Vec3, w: f32, side: Vec3) {
        let (len, d) = (a.distance(b), (b - a).normalize_or(Vec3::Y));
        let (s, t) = (side * (w * 0.5), d.cross(side) * (w * 0.5));
        let corner = [s + t, t - s, -s - t, s - t];
        for c in corner {
            self.alu(a + c, b + c, 0.025, 7);
        }
        let bays = (len / (w * 1.1)).round().max(1.0) as usize;
        for f in 0..4 {
            let (c, e) = (corner[f], corner[(f + 1) % 4]);
            for k in 0..bays {
                let at = |k: usize| a + d * (len * k as f32 / bays as f32);
                let (p, q) = if (k + f) % 2 == 0 { (c, e) } else { (e, c) };
                self.alu(at(k) + p, at(k + 1) + q, 0.011, 4);
            }
            for end in [a + d * 0.02, b - d * 0.02] {
                self.alu(end + c, end + e, 0.018, 5);
            }
        }
        // where two pieces are bolted together
        for k in 1..(len / 2.0).round() as usize {
            let m = a + d * (len * k as f32 / (len / 2.0).round());
            for c in corner {
                self.tube(m + c - d * 0.05, m + c + d * 0.05, 0.034, 7, METAL, (0.0, 0.2), [0.6, 0.62, 0.66], 0.4);
            }
        }
    }

    /// A filled bag lying on the ground.
    fn bag(&mut self, p: Vec3, yaw: f32, tone: f32) {
        let (sn, cs) = yaw.sin_cos();
        let (rings, n) = (6usize, 8usize);
        let first = self.v.len() as u16;
        for j in 0..=rings {
            let a = j as f32 / rings as f32 * 2.0 - 1.0;
            // flat at its ends, where it is tied
            let r = (1.0 - a.abs().powi(3)).max(0.0).sqrt();
            for k in 0..=n {
                let (s, c) = (k as f32 / n as f32 * std::f32::consts::TAU).sin_cos();
                let l = vec3(a * 0.30, 0.085 + 0.085 * s * r.max(0.25), 0.16 * c * r.max(0.4));
                let m = vec3(a.powi(3), s, 0.5 * c);
                let turn = |v: Vec3| vec3(v.x * cs - v.z * sn, v.y, v.x * sn + v.z * cs);
                self.vert(p + turn(l), turn(m), uv(BAG, j as f32 / rings as f32, k as f32 / n as f32), [tone; 3], 0.9);
            }
        }
        let w = n as u16 + 1;
        for j in 0..rings as u16 {
            for k in 0..n as u16 {
                let a = first + j * w + k;
                self.quad(a, a + w, a + w + 1, a + 1);
            }
        }
    }

    /// Plate, struts and two bags below a post.
    fn foot(&mut self, p: Vec3, r: f32, high: f32, seed: usize) {
        self.block(p - vec3(r, 0.10, r), p + vec3(r, 0.025, r), METAL, [0.52, 0.54, 0.58], 0.4);
        for (x, z) in [(-1.0f32, 0.0f32), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
            self.alu(p + vec3(x, 0.0, z) * (r * 0.95) + Vec3::Y * 0.03, p + Vec3::Y * high, 0.016, 5);
        }
        for (k, z) in [-1.0f32, 1.0].into_iter().enumerate() {
            let yaw = 0.25 * ((seed * 2 + k) as f32 * 2.4).sin();
            self.bag(p + vec3(0.03 * z, 0.02, z * (r * 0.62 + 0.05)), yaw, 0.92 + 0.08 * ((seed + k) % 2) as f32);
        }
    }

    /// A pole with a pennant of two tails that the wind holds out to `s`.
    fn pennant(&mut self, p: Vec3, s: f32, high: f32, c: f32) {
        self.alu(p, p + Vec3::Y * high, 0.014, 5);
        let n = 6usize;
        for back in [1.0f32, -1.0] {
            let first = self.v.len() as u16;
            for k in 0..=n {
                let t = k as f32 / n as f32;
                let w = 0.06 * t * (t * 7.0 + s).sin();
                let m = vec3(-s * 0.42 * (t * 7.0 + s).cos() * t, 0.0, 1.0) * back;
                let col = (if t < 0.45 { BLUE } else { ORANGE }).map(|v| v * c);
                // the tails: the middle of the cloth ends sooner
                for y in [0.0f32, 0.5, 1.0] {
                    let x = t * if y == 0.5 { 0.62 } else { 0.86 };
                    self.vert(p + vec3(s * x, high - 0.04 - 0.5 * y, w), m, uv(PLAIN, 0.5, 0.5), col, CLOTH);
                }
            }
            for k in 0..n as u16 {
                for y in 0..2 {
                    let a = first + 3 * k + y;
                    self.quad(a, a + 3, a + 4, a + 1);
                }
            }
        }
    }

    fn done(self, tex: &Texture2D) -> StaticMesh {
        StaticMesh::new(&Mesh { vertices: self.v, indices: self.i, texture: Some(tex.clone()) })
    }
}

/// The start arch. `feet`: how far below the middle the ground is, left and right.
fn arch(o: Vec3, x: Vec3, z: Vec3, feet: [f32; 2]) -> Build {
    let mut b = Build::new(o, x, z);
    let (hw, ht) = ARCH;
    let w = 0.34;
    for (k, s) in [-1.0f32, 1.0].into_iter().enumerate() {
        let (foot, top) = (vec3(s * hw, feet[k], 0.0), vec3(s * hw, ht - w * 0.5, 0.0));
        b.foot(foot, 0.62, 0.75, k);
        b.truss(foot + Vec3::Y * 0.03, top, w, Vec3::X);
        // the long sleeve in front, held by a clamp above and below
        let (lo, hi) = (feet[k] + 0.75, ht - 0.85);
        for front in [-1.0f32, 1.0] {
            let z = front * (w * 0.5 + 0.05);
            let (l, r) = if front < 0.0 { (0.27, -0.27) } else { (-0.27, 0.27) };
            let at = |x: f32, y: f32| vec3(s * hw + x, y, z);
            b.cloth([at(l, lo), at(r, lo), at(r, hi), at(l, hi)], (4, 12), 0.03, SLEEVE, [1.0; 3], true);
            for y in [lo, hi] {
                b.alu(at(-0.29, y), at(0.29, y), 0.02, 6);
            }
        }
    }
    let end = hw + w * 0.5;
    b.truss(vec3(-end, ht, 0.0), vec3(end, ht, 0.0), w, Vec3::Z);
    // the print: two bars hold it above and below the beam
    let (lo, hi) = (ht - 0.62, ht + 0.66);
    for front in [-1.0f32, 1.0] {
        let z = front * (w * 0.5 + 0.07);
        for y in [lo, hi] {
            b.alu(vec3(-end, y, z), vec3(end, y, z), 0.022, 7);
        }
        let (l, r) = if front < 0.0 { (end, -end) } else { (-end, end) };
        b.cloth([vec3(l, lo, z), vec3(r, lo, z), vec3(r, hi, z), vec3(l, hi, z)], (32, 5), 0.05, START, [1.0; 3], false);
        for k in 0..=4 {
            let x = (k as f32 / 2.0 - 1.0) * (end - 0.06);
            b.alu(vec3(x, lo - 0.03, z * 0.86), vec3(x, hi + 0.03, z * 0.86), 0.018, 5);
            for y in [lo, hi, ht - w * 0.5, ht + w * 0.5] {
                b.block(vec3(x - 0.04, y - 0.035, z * 0.8 - 0.03), vec3(x + 0.04, y + 0.035, z * 0.8 + 0.05), DARK, [1.0; 3], 0.45);
            }
        }
    }
    for s in [-1.0f32, 1.0] {
        b.pennant(vec3(s * (hw + w * 0.5), ht + w * 0.5, 0.0), s, 1.5, 1.0);
    }
    // the case of the lamps hangs below, each lamp with its hood
    let (n, apart, r, y) = LAMPS;
    let wide = (n as f32 - 1.0) * 0.5 * apart + 0.3;
    b.block(vec3(-wide, y - 0.25, -0.09), vec3(wide, y + 0.25, 0.09), DARK, [1.0; 3], 0.5);
    for s in [-1.0f32, 1.0] {
        b.alu(vec3(s * wide * 0.8, y + 0.25, 0.0), vec3(s * wide * 0.8, ht - w * 0.5, 0.0), 0.02, 6);
    }
    for k in 0..n {
        let x = (k as f32 - (n as f32 - 1.0) * 0.5) * apart;
        for k in 0..8 {
            let a = |k: usize| (k as f32 / 8.0 * 1.3 - 0.15) * std::f32::consts::PI;
            let (p, q) = (a(k), a(k + 1));
            let at = |t: f32, z: f32| vec3(x + (r + 0.02) * t.cos(), y + (r + 0.02) * t.sin(), z);
            for s in [1.0f32, -1.0] {
                let m = vec3((p + q).cos() * 0.0 + ((p + q) * 0.5).cos(), ((p + q) * 0.5).sin(), 0.0) * s;
                let v = [(p, -0.09), (q, -0.09), (q, -0.25), (p, -0.25)].map(|(t, z)| b.vert(at(t, z), m, uv(DARK, 0.5, 0.5), [1.0; 3], 0.5));
                b.quad(v[0], v[1], v[2], v[3]);
            }
        }
    }
    b
}

/// A gate of the course. `legs`: the ground below each post, as metres below
/// the opening; none where it hangs free. `col`: of pads and print, `mark`: of
/// the boxes at the corners.
fn gate(g: &Gate, legs: [Option<f32>; 2], pole: Option<f32>, col: [f32; 3], mark: [f32; 3]) -> Build {
    let mut b = Build::new(g.c, g.side(), g.normal());
    let (hw, ht) = (g.half_width(), g.height());
    for (k, s) in [-1.0f32, 1.0].into_iter().enumerate() {
        let Some(leg) = legs[k].filter(|l| *l > 0.1) else { continue };
        let p = vec3(s * hw, -leg, 0.0);
        b.foot(p, 0.42, (leg * 0.5).clamp(0.1, 0.5), k);
        b.alu(p, vec3(s * hw, 0.0, 0.0), 0.045, 8);
        // the joint of a pole that can be pulled out
        if leg > 1.2 {
            b.tube(vec3(s * hw, -leg * 0.5 - 0.06, 0.0), vec3(s * hw, -leg * 0.5 + 0.06, 0.0), 0.058, 8, DARK, (0.0, 1.0), [1.0; 3], 0.5);
        }
    }
    if g.shape == 6 {
        let (l, r, top) = (vec3(-hw, 0.0, 0.0), vec3(hw, 0.0, 0.0), vec3(0.0, ht + 1.0, 0.0));
        for (a, e) in [(l, top), (top, r), (r, l)] {
            b.padded(a, e, 0.1, col);
        }
    } else {
        for s in [-1.0f32, 1.0] {
            b.padded(vec3(s * hw, 0.0, 0.0), vec3(s * hw, ht, 0.0), 0.1, col);
        }
        b.padded(vec3(-hw - 0.1, ht, 0.0), vec3(hw + 0.1, ht, 0.0), 0.1, col);
        // the print above the bar, in a frame of thin tube
        let (part, high) = (if g.shape == 5 { FINISH } else { GATE }, if g.shape == 3 { 2.2 } else { 2.0 });
        let (lo, hi) = (ht + 0.14, ht + 0.1 + high);
        for s in [-1.0f32, 1.0] {
            b.alu(vec3(s * hw, ht, 0.0), vec3(s * hw, hi, 0.0), 0.024, 6);
            b.pennant(vec3(s * hw, hi, 0.0), s, 0.95, col[0]);
        }
        b.alu(vec3(-hw, hi, 0.0), vec3(hw, hi, 0.0), 0.024, 6);
        let w = hw - 0.03;
        b.cloth([vec3(w, lo, 0.0), vec3(-w, lo, 0.0), vec3(-w, hi, 0.0), vec3(w, hi, 0.0)], (10, 5), 0.06, part, col, false);
    }
    // a flag beside it, off the racing line
    if let Some(deep) = pole {
        let (x, top) = (hw + 3.8, 8.0 - deep);
        b.foot(vec3(x, -deep, 0.0), 0.42, 0.5, 2);
        b.alu(vec3(x, -deep, 0.0), vec3(x, top, 0.0), 0.04, 7);
        b.cloth([vec3(x + 0.85, top - 5.6, 0.0), vec3(x + 0.05, top - 5.6, 0.0), vec3(x + 0.05, top, 0.0), vec3(x + 0.85, top - 0.3, 0.0)], (4, 10), 0.10, SLEEVE, col, true);
        b.alu(vec3(x, top, 0.0), vec3(x + 0.85, top - 0.3, 0.0), 0.015, 5);
    }
    for s in [-1.0f32, 1.0] {
        for y in [0.15f32, ht - 0.15] {
            // (a triangle has none of its corners there)
            let x = if g.shape == 6 { s * hw * (1.0 - y / (ht + 1.0)) } else { s * hw };
            b.block(vec3(x - 0.12, y - 0.12, -0.12), vec3(x + 0.12, y + 0.12, 0.12), PLAIN, mark, MARK);
        }
    }
    b
}

/// The meshes of what stands, each made again when something of it changes.
pub struct Look {
    tex: Texture2D,
    glow: Texture2D,
    /// light hides nothing that is behind it
    light: Option<Material>,
    gates: Vec<(Vec<u32>, StaticMesh)>,
    arch: Option<(Vec<u32>, StaticMesh)>,
}

fn bits(v: impl IntoIterator<Item = f32>) -> Vec<u32> {
    v.into_iter().map(f32::to_bits).collect()
}

/// For `shaders::check`.
#[cfg(not(target_arch = "wasm32"))]
pub fn check() {
    light();
}

fn light() -> Option<Material> {
    use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Comparison, Equation, PipelineParams};
    let blend = BlendState::new(Equation::Add, BlendFactor::Value(BlendValue::SourceAlpha), BlendFactor::One);
    let pipeline_params = PipelineParams { depth_write: false, depth_test: Comparison::LessOrEqual, color_blend: Some(blend), ..Default::default() };
    load_material(ShaderSource::Glsl { vertex: GLOW_VS, fragment: GLOW_FS }, MaterialParams { pipeline_params, ..Default::default() })
        .map_err(|e| eprintln!("gates: no glow ({e:?})"))
        .ok()
}

const GLOW_VS: &str = "#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying lowp vec2 uv;
varying lowp vec4 color;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1.0);
    color = color0 / 255.0;
    uv = texcoord;
}";
const GLOW_FS: &str = "#version 100
varying lowp vec2 uv;
varying lowp vec4 color;
uniform sampler2D Texture;
void main() {
    gl_FragColor = color * texture2D(Texture, uv);
}";

/// A round light, strongest in the middle.
fn glow() -> Texture2D {
    let n = 64u16;
    let at = |x: u16, y: u16| {
        let r = (x as f32 - 31.5).hypot(y as f32 - 31.5) / 32.0;
        ((1.0 - r).max(0.0).powf(2.2) * 255.0) as u8
    };
    let bytes = (0..n).flat_map(|y| (0..n).flat_map(move |x| [255, 255, 255, at(x, y)])).collect();
    Texture2D::from_image(&Image { width: n, height: n, bytes })
}

impl Look {
    pub fn new(img: &Image) -> Look {
        let tex = Texture2D::from_image(img);
        tex.set_trilinear_mipmaps();
        set_anisotropy(&tex, 8);
        Look { tex, glow: glow(), light: light(), gates: Vec::new(), arch: None }
    }

    /// Gate `i`; its light is that of the material in use.
    pub fn gate(&mut self, i: usize, g: &Gate, legs: [Option<f32>; 2], pole: Option<f32>, col: Color, mark: Color) {
        let (col, mark) = ([col.r, col.g, col.b], [mark.r, mark.g, mark.b]);
        let leg = |l: Option<f32>| l.map_or(f32::MAX, |l| (l * 50.0).round());
        let key = bits(g.c.to_array().into_iter().chain([g.yaw, g.shape as f32, leg(legs[0]), leg(legs[1]), leg(pole)]).chain(col).chain(mark));
        let make = || (key.clone(), gate(g, legs, pole, col, mark).done(&self.tex));
        match self.gates.get(i) {
            Some(had) if had.0 == key => {}
            Some(_) => self.gates[i] = make(),
            // (they come one after the other, but not all are in sight)
            None => {
                while self.gates.len() < i {
                    self.gates.push((Vec::new(), Build::new(Vec3::ZERO, Vec3::X, Vec3::Z).nothing(&self.tex)));
                }
                let m = make();
                self.gates.push(m);
            }
        }
        self.gates[i].1.draw();
    }

    pub fn arch(&mut self, at: &Arch) {
        let key = bits(at.o.to_array().into_iter().chain(at.x.to_array()).chain(at.feet));
        if self.arch.as_ref().is_none_or(|a| a.0 != key) {
            self.arch = Some((key, arch(at.o, at.x, at.z(), at.feet).done(&self.tex)));
        }
        self.arch.as_ref().unwrap().1.draw();
    }

    /// The glasses of the lamps of the arch. With no material in use.
    pub fn lamps(&self, at: &Arch, countdown: f32, night: bool, eye: Vec3) {
        let (n, apart, r, y) = LAMPS;
        let far = at.o.distance(eye);
        let haze = (1.0 - (far - 150.0) / 150.0).clamp(0.0, 1.0);
        let mut shine = Vec::new();
        for k in 0..n {
            let (on, c) = lamp(k, countdown);
            let p = at.o + at.x * ((k as f32 - (n as f32 - 1.0) * 0.5) * apart) + Vec3::Y * y - at.z() * 0.12;
            let k = if on { 1.0 } else { 0.10 };
            let face = |p: Vec3, r: f32, col: Color, x: Vec3, y: Vec3| {
                let v = [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
                v.map(|(a, b)| Vertex::new2(p + x * (a * r) + y * (b * r), vec2(a * 0.5 + 0.5, b * 0.5 + 0.5), col))
            };
            // the glass, bright in its middle
            let disc: Vec<Vertex> = std::iter::once((Vec3::ZERO, if on { 0.65 } else { 0.0 }))
                .chain((0..12).map(|i| {
                    let (s, c) = (i as f32 / 12.0 * std::f32::consts::TAU).sin_cos();
                    (at.x * (c * r) + Vec3::Y * (s * r), 0.0)
                }))
                .map(|(d, w)| Vertex::new2(p + d, Vec2::ZERO, Color::new((c[0] + (1.0 - c[0]) * w) * k, (c[1] + (1.0 - c[1]) * w) * k, (c[2] + (1.0 - c[2]) * w) * k, haze)))
                .collect();
            let fan: Vec<u16> = (0..12u16).flat_map(|i| [0, 1 + i, 1 + (i + 1) % 12, 0, 1 + (i + 1) % 12, 1 + i]).collect();
            draw_triangles(&disc, &fan, None);
            if on && (eye - p).dot(at.z()) < 0.0 {
                let d = (eye - p).normalize_or(Vec3::Z);
                let x = d.cross(Vec3::Y).normalize_or(Vec3::X);
                let (size, a) = if night { (1.3, 0.40) } else { (0.6, 0.25) };
                shine.push(face(p + d * 0.16, size, Color::new(c[0], c[1], c[2], a * haze), x, x.cross(d)));
            }
        }
        self.begin();
        for s in shine {
            draw_triangles(&s, &TWO_SIDED, Some(&self.glow));
        }
    }

    /// From here on light is drawn.
    pub fn begin(&self) {
        if let Some(m) = &self.light {
            gl_use_material(m);
        }
    }

    /// At night the boxes at the corners of a gate shine.
    pub fn shine(&self, g: &Gate, c: Color, eye: Vec3) {
        let d = (eye - g.c).normalize_or(Vec3::Z);
        let x = d.cross(Vec3::Y).normalize_or(Vec3::X);
        let y = x.cross(d);
        let a = 0.5 * (1.0 - (eye.distance(g.c) - 120.0) / 120.0).clamp(0.0, 1.0);
        if a <= 0.0 {
            return;
        }
        for s in [-1.0f32, 1.0] {
            for h in [0.15f32, g.height() - 0.15] {
                let w = if g.shape == 6 { g.half_width() * (1.0 - h / (g.height() + 1.0)) } else { g.half_width() };
                let p = g.c + g.side() * (s * w) + Vec3::Y * h + d * 0.2;
                let v = [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
                let v = v.map(|(a0, b)| Vertex::new2(p + (x * a0 + y * b) * 0.8, vec2(a0 * 0.5 + 0.5, b * 0.5 + 0.5), Color { a, ..c }));
                draw_triangles(&v, &TWO_SIDED, Some(&self.glow));
            }
        }
    }
}

impl Build {
    fn nothing(mut self, tex: &Texture2D) -> StaticMesh {
        self.v.push(Vertex::new2(Vec3::ZERO, Vec2::ZERO, WHITE));
        self.i.extend([0, 0, 0]);
        self.done(tex)
    }
}

/// Where the start arch stands: the middle between its posts, across, and how
/// far the ground at each post is from there.
pub struct Arch {
    pub o: Vec3,
    pub x: Vec3,
    pub feet: [f32; 2],
}

impl Arch {
    /// Before the pad, each foot on its own ground.
    pub fn at((pad, yaw): (Vec3, f32), ground: impl Fn(f32, f32) -> f32) -> Arch {
        let turn = Quat::from_rotation_y(yaw);
        let ahead = if pad == Vec3::ZERO && yaw == 0.0 { 40.0 } else { 7.0 };
        // across from right to left, as the gates have it
        let (x, o) = (turn * Vec3::NEG_X, pad + turn * Vec3::NEG_Z * ahead);
        let feet = [-1.0f32, 1.0].map(|s| {
            let p = o + x * (s * ARCH.0);
            ground(p.x, p.z)
        });
        let y = feet[0].max(feet[1]);
        Arch { o: o.with_y(y), x, feet: feet.map(|f| f - y) }
    }

    /// The way one flies.
    pub fn z(&self) -> Vec3 {
        self.x.cross(Vec3::Y)
    }

    /// Its shadow, and that it is there at all, in two posts and a beam.
    pub fn bars(&self) -> [(Vec3, Vec3, f32); 3] {
        let (hw, ht) = ARCH;
        let post = |s: f32, f: f32| (self.o + self.x * (s * hw) + Vec3::Y * f, self.o + self.x * (s * hw) + Vec3::Y * ht, 0.34);
        let beam = (self.o - self.x * hw + Vec3::Y * ht, self.o + self.x * hw + Vec3::Y * ht, 1.28);
        [post(-1.0, self.feet[0]), post(1.0, self.feet[1]), beam]
    }
}

/// Is lamp `k` lit, and in which colour: with every second of the countdown one
/// more pair from outside to the middle, in amber, then all of them green.
fn lamp(k: usize, countdown: f32) -> (bool, [f32; 3]) {
    if countdown <= 0.0 {
        return (true, [0.25, 1.0, 0.40]);
    }
    let from_outside = k.min(LAMPS.0 - 1 - k) as f32;
    (countdown <= 3.0 - from_outside, [1.0, 0.62, 0.10])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fine(b: &Build, what: &str) {
        assert!(b.v.len() < 9000 && b.i.len() % 3 == 0 && b.i.iter().all(|i| (*i as usize) < b.v.len()), "{what}: {} corners", b.v.len());
        for v in &b.v {
            assert!(v.position.is_finite() && (v.normal.truncate().length() - 1.0).abs() < 1e-3, "{what}: {v:?}");
            assert!((0.0..=1.0).contains(&v.uv.x) && (0.0..=1.0).contains(&v.uv.y), "{what}: {v:?}");
        }
    }

    #[test]
    fn every_gate_is_built_around_its_opening() {
        for shape in [0u8, 3, 4, 5, 6] {
            let g = Gate { c: vec3(10.0, 20.0, 30.0), yaw: 0.7, flash: 0.0, shape };
            let b = gate(&g, [Some(3.0), Some(1.0)], Some(2.5), [1.0; 3], [1.0; 3]);
            fine(&b, &format!("shape {shape}"));
            // nothing hangs in the opening
            for v in &b.v {
                let (x, y) = ((v.position - g.c).dot(g.side()).abs(), v.position.y - g.c.y);
                let edge = if shape == 6 { g.half_width() * (1.0 - y / (g.height() + 1.0)) } else { g.half_width() };
                assert!(!(y > 0.15 && y < g.height() - 0.3 && x < edge - 0.3), "shape {shape}: {x} {y}");
            }
            // without ground below, no legs
            let low = gate(&g, [None; 2], None, [1.0; 3], [1.0; 3]).v.iter().map(|v| v.position.y).fold(f32::MAX, f32::min);
            assert!(low > g.c.y - 0.2, "{low}");
        }
    }

    #[test]
    fn the_start_arch_stands_on_its_ground_and_leaves_the_way_free() {
        for (yaw, slope) in [(0.0f32, 0.0f32), (2.1, 0.2), (-1.0, -0.3)] {
            let pad = vec3(50.0, 3.0, -20.0);
            let a = Arch::at((pad, yaw), |x, _| 3.0 + (x - 50.0) * slope);
            let ahead = Quat::from_rotation_y(yaw) * Vec3::NEG_Z;
            assert!((a.z() - ahead).length() < 1e-4, "{} {ahead}", a.z());
            assert!(((a.o - pad).with_y(0.0) - ahead * 7.0).length() < 1e-3);
            let b = arch(a.o, a.x, a.z(), a.feet);
            fine(&b, "arch");
            for v in &b.v {
                let d = v.position - a.o;
                assert!(!(d.dot(a.x).abs() < 3.2 && d.y < 3.1), "in the way: {d}");
            }
            for (k, s) in [-1.0f32, 1.0].into_iter().enumerate() {
                let p = a.o + a.x * (s * ARCH.0);
                assert!((a.o.y + a.feet[k] - (3.0 + (p.x - 50.0) * slope)).abs() < 1e-3);
            }
        }
    }

    #[test]
    fn the_lamps_count_down_from_outside_and_turn_green() {
        let lit = |t: f32| (0..5).map(|k| lamp(k, t).0 as u8).collect::<Vec<_>>();
        assert_eq!((lit(3.5), lit(2.9), lit(1.9), lit(0.9), lit(0.0)), (vec![0; 5], vec![1, 0, 0, 0, 1], vec![1, 1, 0, 1, 1], vec![1; 5], vec![1; 5]));
        assert!(lamp(2, 0.9).1[0] > 0.9 && lamp(2, 0.0).1[0] < 0.5, "amber, then green");
    }

    /// Blue, white and orange stay apart for every common kind of colour
    /// blindness, by their brightness too.
    #[test]
    fn the_picture_is_there_and_its_bands_are_full_of_contrast() {
        let img = picture();
        assert_eq!((img.width as f32, img.height as f32), SIZE);
        let lum = |x: f32, y: f32| {
            let c = img.get_pixel(x as u32, y as u32);
            0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b
        };
        let row: Vec<f32> = (0..PAD[2] as usize).map(|x| lum(PAD[0] + x as f32, PAD[1] + 20.0)).collect();
        let (lo, hi) = row.iter().fold((1.0f32, 0.0f32), |a, v| (a.0.min(*v), a.1.max(*v)));
        let mean = row.iter().sum::<f32>() / row.len() as f32;
        assert!(hi > 1.8 * lo && (0.5..0.8).contains(&mean), "{lo} {hi} {mean}");
    }
}
